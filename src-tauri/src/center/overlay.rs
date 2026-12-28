//! The Control Center on screen, with what Windows has built in: Direct2D for
//! drawing, DirectComposition to blend with the game, Core Audio for the
//! volume and Windows.Data.Pdf for manuals. All of it exists only while the
//! panel is open.

use std::cell::RefCell;
use std::path::Path;
use std::time::Instant;

use windows::core::{w, Interface, Result, PCWSTR};
use windows::Data::Pdf::{PdfDocument, PdfPageRenderOptions};
use windows::Storage::Streams::{DataReader, DataWriter, InMemoryRandomAccessStream};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Direct2D::Common::*;
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::Graphics::Direct3D::*;
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::DirectComposition::*;
use windows::Win32::Graphics::DirectWrite::*;
use windows::Win32::Graphics::Dwm::DwmFlush;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::Win32::Graphics::Dxgi::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::Graphics::Imaging::*;
use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;
use windows::Win32::Media::Audio::{eConsole, eRender, IMMDeviceEnumerator, MMDeviceEnumerator};
use windows::Win32::System::Com::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::SystemInformation::GetLocalTime;
use windows::Win32::System::Threading::{AttachThreadInput, GetCurrentThreadId};
use windows::Win32::UI::HiDpi::{SetThreadDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2};
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows_numerics::{Matrix3x2, Vector2};

use super::panel::{Input, Item, Panel};

const HOTKEY: i32 = 1;

/// What reached the panel's window or its thread.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Event {
    /// Ctrl + F12
    Hotkey,
    Input(Input),
    MouseMove(f32, f32),
    Click(f32, f32),
}

thread_local! {
    static EVENTS: RefCell<Vec<Event>> = const { RefCell::new(Vec::new()) };
}

/// Gets this thread ready for the panel; keep it as long as it's used.
pub struct Session;

impl Session {
    pub fn start() -> Session {
        // SAFETY: plain calls; the hotkey is taken back when this is dropped
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
            // Windows tells us about the keys: nothing to poll
            let _ = RegisterHotKey(None, HOTKEY, MOD_CONTROL | MOD_NOREPEAT, VK_F12.0 as u32);
        }
        Session
    }

    /// Waits up to `ms` for something to happen, and says what did.
    pub fn events(&self, ms: u32) -> Vec<Event> {
        // SAFETY: a message loop for this thread's own windows
        unsafe {
            MsgWaitForMultipleObjectsEx(None, ms, QS_ALLINPUT, MWMO_INPUTAVAILABLE);
            let mut msg = MSG::default();
            while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                if msg.message == WM_HOTKEY && msg.hwnd.is_invalid() {
                    push(Event::Hotkey);
                }
                DispatchMessageW(&msg);
            }
        }
        EVENTS.with(|e| std::mem::take(&mut *e.borrow_mut()))
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        // SAFETY: as in `start`
        unsafe {
            let _ = UnregisterHotKey(None, HOTKEY);
            CoUninitialize();
        }
    }
}

fn push(e: Event) {
    EVENTS.with(|q| q.borrow_mut().push(e));
}

extern "system" fn window_proc(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let at = || ((l.0 & 0xffff) as i16 as f32, ((l.0 >> 16) & 0xffff) as i16 as f32);
    match msg {
        WM_KEYDOWN => {
            let input = match VIRTUAL_KEY(w.0 as u16) {
                VK_UP => Some(Input::Up),
                VK_DOWN => Some(Input::Down),
                VK_LEFT | VK_PRIOR => Some(Input::Left),
                VK_RIGHT | VK_NEXT => Some(Input::Right),
                VK_RETURN | VK_SPACE => Some(Input::Ok),
                VK_ESCAPE | VK_BACK => Some(Input::Back),
                _ => None,
            };
            if let Some(i) = input {
                // A held arrow repeats; a held Enter must not confirm twice
                if l.0 & (1 << 30) == 0 || !matches!(i, Input::Ok | Input::Back) {
                    push(Event::Input(i));
                }
            }
            LRESULT(0)
        }
        WM_MOUSEMOVE => {
            push(Event::MouseMove(at().0, at().1));
            LRESULT(0)
        }
        WM_LBUTTONUP => {
            push(Event::Click(at().0, at().1));
            LRESULT(0)
        }
        // Alt + F4 is "back", so the game is always let go properly
        WM_CLOSE => {
            push(Event::Input(Input::Back));
            LRESULT(0)
        }
        // SAFETY: the default handling, with what Windows gave
        _ => unsafe { DefWindowProcW(hwnd, msg, w, l) },
    }
}

/// The biggest visible window of these programs: the game's.
pub fn game_window(pids: &[u32]) -> Option<HWND> {
    struct Search<'a> {
        pids: &'a [u32],
        best: Option<(i64, HWND)>,
    }
    unsafe extern "system" fn each(hwnd: HWND, data: LPARAM) -> windows::core::BOOL {
        let search = &mut *(data.0 as *mut Search);
        let mut pid = 0;
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        if search.pids.contains(&pid) && IsWindowVisible(hwnd).as_bool() {
            let mut r = RECT::default();
            let _ = GetWindowRect(hwnd, &mut r);
            let area = (r.right - r.left) as i64 * (r.bottom - r.top) as i64;
            if search.best.map_or(true, |(a, _)| area > a) {
                search.best = Some((area, hwnd));
            }
        }
        true.into()
    }
    let mut search = Search { pids, best: None };
    // SAFETY: the callback runs before this returns, while `search` lives
    unsafe {
        let _ = EnumWindows(Some(each), LPARAM(&mut search as *mut _ as isize));
    }
    search.best.map(|(_, h)| h)
}

/// Gives a window the keyboard, as RetroBat's own panel does: Windows only
/// lets the program in front hand it over, so join its input first.
pub fn bring_to_front(hwnd: HWND) {
    // SAFETY: plain window calls; a joined thread is always let go
    unsafe {
        if SetForegroundWindow(hwnd).as_bool() && GetForegroundWindow() == hwnd {
            return;
        }
        let front = GetForegroundWindow();
        let theirs = GetWindowThreadProcessId(front, None);
        let ours = GetCurrentThreadId();
        // Joining a program that hangs would hang this one too
        let join = theirs != 0 && theirs != ours && !IsHungAppWindow(front).as_bool();
        if join {
            let _ = AttachThreadInput(ours, theirs, true);
        }
        let _ = BringWindowToTop(hwnd);
        let _ = SetForegroundWindow(hwnd);
        if join {
            let _ = AttachThreadInput(ours, theirs, false);
        }
    }
}

/// Back to the game: a fullscreen one may have minimised itself.
pub fn return_to(hwnd: HWND) {
    // SAFETY: plain window calls
    unsafe {
        if IsIconic(hwnd).as_bool() {
            let _ = ShowWindowAsync(hwnd, SW_RESTORE);
        }
    }
    bring_to_front(hwnd);
}

/// The volume of Windows' default output.
pub struct Volume(IAudioEndpointVolume);

impl Volume {
    pub fn open() -> Option<Volume> {
        // SAFETY: COM calls on a thread that started COM
        unsafe {
            let devices: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).ok()?;
            let device = devices.GetDefaultAudioEndpoint(eRender, eConsole).ok()?;
            device.Activate(CLSCTX_ALL, None).ok().map(Volume)
        }
    }
    /// 0 to 100, and whether it's muted.
    pub fn get(&self) -> (i32, bool) {
        // SAFETY: as above
        unsafe {
            let level = self.0.GetMasterVolumeLevelScalar().unwrap_or(0.0);
            ((level * 100.0).round() as i32, self.0.GetMute().is_ok_and(|m| m.as_bool()))
        }
    }
    pub fn set(&self, level: i32) {
        // SAFETY: as above
        unsafe {
            let _ = self.0.SetMasterVolumeLevelScalar(level.clamp(0, 100) as f32 / 100.0, std::ptr::null());
        }
    }
    pub fn mute(&self, on: bool) {
        // SAFETY: as above
        unsafe {
            let _ = self.0.SetMute(on, std::ptr::null());
        }
    }
}

/// A manual or a map: a PDF, or a single picture.
pub enum Document {
    Pdf(PdfDocument),
    Picture(Vec<u8>),
}

impl Document {
    pub fn read(bytes: Vec<u8>) -> Result<Document> {
        if !bytes.starts_with(b"%PDF") {
            return Ok(Document::Picture(bytes));
        }
        let stream = InMemoryRandomAccessStream::new()?;
        let writer = DataWriter::CreateDataWriter(&stream)?;
        writer.WriteBytes(&bytes)?;
        writer.StoreAsync()?.join()?;
        writer.DetachStream()?;
        stream.Seek(0)?;
        Ok(Document::Pdf(PdfDocument::LoadFromStreamAsync(&stream)?.join()?))
    }

    pub fn pages(&self) -> u32 {
        match self {
            Document::Pdf(d) => d.PageCount().unwrap_or(1).max(1),
            Document::Picture(_) => 1,
        }
    }

    /// A page as a picture file, about as big as it will be shown.
    fn page(&self, index: u32, width: f32, height: f32) -> Result<Vec<u8>> {
        let d = match self {
            Document::Picture(bytes) => return Ok(bytes.clone()),
            Document::Pdf(d) => d,
        };
        let page = d.GetPage(index)?;
        let size = page.Size()?;
        let fit = (width / size.Width.max(1.0)).min(height / size.Height.max(1.0));
        let options = PdfPageRenderOptions::new()?;
        options.SetDestinationWidth((size.Width * fit).max(1.0) as u32)?;
        options.SetDestinationHeight((size.Height * fit).max(1.0) as u32)?;
        let stream = InMemoryRandomAccessStream::new()?;
        page.RenderWithOptionsToStreamAsync(&stream, &options)?.join()?;
        let len = stream.Size()? as u32;
        let reader = DataReader::CreateDataReader(&stream.GetInputStreamAt(0)?)?;
        reader.LoadAsync(len)?.join()?;
        let mut bytes = vec![0; len as usize];
        reader.ReadBytes(&mut bytes)?;
        Ok(bytes)
    }
}

/// What the panel shows besides its items.
pub struct View<'a> {
    pub panel: &'a Panel,
    pub title: &'a str,
    pub system: &'a str,
    pub played: String,
    pub volume: Option<(i32, bool)>,
    /// A line at the bottom, in place of the button hints.
    pub note: Option<&'a str>,
    /// The page shown and how many there are, while reading.
    pub page: Option<(u32, u32)>,
}

struct Fonts {
    title: IDWriteTextFormat,
    body: IDWriteTextFormat,
    small: IDWriteTextFormat,
    icon: IDWriteTextFormat,
    centered: IDWriteTextFormat,
}

/// The window over the game. Closes when dropped.
pub struct Overlay {
    pub hwnd: HWND,
    area: RECT,
    /// Sizes below are for a screen 1080 high.
    scale: f32,
    opened: Instant,
    settled: bool,
    d2d: ID2D1DeviceContext,
    swap: IDXGISwapChain1,
    fonts: Fonts,
    glows: [(ID2D1RadialGradientBrush, f32, f32); 3],
    brush: ID2D1SolidColorBrush,
    wic: IWICImagingFactory,
    art: Option<ID2D1Bitmap1>,
    page: Option<ID2D1Bitmap1>,
    _composition: (IDCompositionDevice, IDCompositionTarget, IDCompositionVisual),
}

const MARGIN: f32 = 28.0;
const WIDTH: f32 = 500.0;
const PAD: f32 = 26.0;
const ROW: f32 = 62.0;
const GAP: f32 = 8.0;
const LIST_TOP: f32 = 330.0;

fn rgba(rgb: u32, a: f32) -> D2D1_COLOR_F {
    let c = |shift: u32| ((rgb >> shift) & 0xff) as f32 / 255.0;
    D2D1_COLOR_F { r: c(16), g: c(8), b: c(0), a }
}

fn rect(x: f32, y: f32, w: f32, h: f32) -> D2D_RECT_F {
    D2D_RECT_F { left: x, top: y, right: x + w, bottom: y + h }
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}

impl Overlay {
    /// Opens over the screen `game` is on.
    pub fn open(game: Option<HWND>) -> Result<Overlay> {
        // SAFETY: Windows' own APIs, used as documented; every object is
        // reference counted by the bindings
        unsafe {
            let instance: HINSTANCE = GetModuleHandleW(None)?.into();
            let class = w!("RUAControlCenter");
            // Fails harmlessly the second time
            RegisterClassExW(&WNDCLASSEXW {
                cbSize: size_of::<WNDCLASSEXW>() as u32,
                lpfnWndProc: Some(window_proc),
                hInstance: instance,
                hCursor: LoadCursorW(None, IDC_ARROW)?,
                lpszClassName: class,
                ..Default::default()
            });
            let monitor = match game {
                Some(g) => MonitorFromWindow(g, MONITOR_DEFAULTTOPRIMARY),
                None => MonitorFromPoint(POINT::default(), MONITOR_DEFAULTTOPRIMARY),
            };
            let mut info = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
            let _ = GetMonitorInfoW(monitor, &mut info);
            let area = info.rcMonitor;
            let (width, height) = ((area.right - area.left).max(1), (area.bottom - area.top).max(1));
            let hwnd = CreateWindowExW(
                WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOREDIRECTIONBITMAP,
                class,
                w!("RUA Control Center"),
                WS_POPUP,
                area.left,
                area.top,
                width,
                height,
                None,
                None,
                Some(instance),
                None,
            )?;
            Self::draw_on(hwnd, area).inspect_err(|_| {
                let _ = DestroyWindow(hwnd);
            })
        }
    }

    unsafe fn draw_on(hwnd: HWND, area: RECT) -> Result<Overlay> {
        let (width, height) = ((area.right - area.left) as f32, (area.bottom - area.top) as f32);
        let mut device: Option<ID3D11Device> = None;
        let mut result = Ok(());
        // The graphics card, else Windows' software drawing
        for driver in [D3D_DRIVER_TYPE_HARDWARE, D3D_DRIVER_TYPE_WARP] {
            result = D3D11CreateDevice(
                None,
                driver,
                HMODULE::default(),
                D3D11_CREATE_DEVICE_BGRA_SUPPORT,
                None,
                D3D11_SDK_VERSION,
                Some(&mut device),
                None,
                None,
            );
            if result.is_ok() {
                break;
            }
        }
        result?;
        let dxgi: IDXGIDevice = device.ok_or(E_FAIL)?.cast()?;
        let factory: IDXGIFactory2 = dxgi.GetAdapter()?.GetParent()?;
        let swap = factory.CreateSwapChainForComposition(
            &dxgi,
            &DXGI_SWAP_CHAIN_DESC1 {
                Width: width as u32,
                Height: height as u32,
                Format: DXGI_FORMAT_B8G8R8A8_UNORM,
                SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
                BufferCount: 2,
                Scaling: DXGI_SCALING_STRETCH,
                SwapEffect: DXGI_SWAP_EFFECT_FLIP_SEQUENTIAL,
                AlphaMode: DXGI_ALPHA_MODE_PREMULTIPLIED,
                ..Default::default()
            },
            None,
        )?;

        let d2d_factory: ID2D1Factory1 = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
        let d2d = d2d_factory.CreateDevice(&dxgi)?.CreateDeviceContext(D2D1_DEVICE_CONTEXT_OPTIONS_NONE)?;
        let target = d2d.CreateBitmapFromDxgiSurface(
            &swap.GetBuffer::<IDXGISurface>(0)?,
            Some(&D2D1_BITMAP_PROPERTIES1 {
                pixelFormat: D2D1_PIXEL_FORMAT {
                    format: DXGI_FORMAT_B8G8R8A8_UNORM,
                    alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
                },
                dpiX: 96.0,
                dpiY: 96.0,
                bitmapOptions: D2D1_BITMAP_OPTIONS_TARGET | D2D1_BITMAP_OPTIONS_CANNOT_DRAW,
                ..Default::default()
            }),
        )?;
        d2d.SetTarget(&target);
        d2d.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);

        let composition: IDCompositionDevice = DCompositionCreateDevice(&dxgi)?;
        let comp_target = composition.CreateTargetForHwnd(hwnd, true)?;
        let visual = composition.CreateVisual()?;
        visual.SetContent(&swap)?;
        comp_target.SetRoot(&visual)?;
        composition.Commit()?;

        let write: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
        let font = |family: PCWSTR, weight, size| -> Result<IDWriteTextFormat> {
            let f = write.CreateTextFormat(
                family,
                None,
                weight,
                DWRITE_FONT_STYLE_NORMAL,
                DWRITE_FONT_STRETCH_NORMAL,
                size,
                w!(""),
            )?;
            f.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER)?;
            f.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)?;
            // "…" where a text is cut off
            let dots = write.CreateEllipsisTrimmingSign(&f)?;
            f.SetTrimming(
                &DWRITE_TRIMMING { granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER, ..Default::default() },
                &dots,
            )?;
            Ok(f)
        };
        let fonts = Fonts {
            title: font(w!("Segoe UI"), DWRITE_FONT_WEIGHT_BOLD, 26.0)?,
            body: font(w!("Segoe UI"), DWRITE_FONT_WEIGHT_SEMI_BOLD, 19.0)?,
            small: font(w!("Segoe UI"), DWRITE_FONT_WEIGHT_NORMAL, 15.0)?,
            // In Windows 10 and 11
            icon: font(w!("Segoe MDL2 Assets"), DWRITE_FONT_WEIGHT_NORMAL, 21.0)?,
            centered: font(w!("Segoe UI"), DWRITE_FONT_WEIGHT_SEMI_BOLD, 19.0)?,
        };
        fonts.title.SetWordWrapping(DWRITE_WORD_WRAPPING_WRAP)?;
        fonts.icon.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_CENTER)?;
        fonts.centered.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_CENTER)?;

        // RUA's three glows: orange, violet, teal
        let glow = |rgb: u32, strength: f32, x: f32, y: f32| -> Result<(ID2D1RadialGradientBrush, f32, f32)> {
            let stops = d2d.CreateGradientStopCollection(
                &[
                    D2D1_GRADIENT_STOP { position: 0.0, color: rgba(rgb, strength) },
                    D2D1_GRADIENT_STOP { position: 1.0, color: rgba(rgb, 0.0) },
                ],
                D2D1_COLOR_SPACE_SRGB,
                D2D1_COLOR_SPACE_SRGB,
                D2D1_BUFFER_PRECISION_8BPC_UNORM,
                D2D1_EXTEND_MODE_CLAMP,
                D2D1_COLOR_INTERPOLATION_MODE_PREMULTIPLIED,
            )?;
            let brush = d2d.CreateRadialGradientBrush(
                &D2D1_RADIAL_GRADIENT_BRUSH_PROPERTIES { radiusX: 430.0, radiusY: 430.0, ..Default::default() },
                None,
                &stops,
            )?;
            Ok((brush, x, y))
        };
        let glows = [glow(0xff8a2b, 0.34, 0.0, 0.0)?, glow(0x7c3aed, 0.40, 1.0, 0.42)?, glow(0x14b8a6, 0.30, 0.1, 1.0)?];

        let mut overlay = Overlay {
            hwnd,
            area,
            // A portrait screen is narrow for its height
            scale: (height / 1080.0).min(width / (WIDTH + 2.0 * MARGIN)).max(0.4),
            opened: Instant::now(),
            settled: false,
            brush: d2d.CreateSolidColorBrush(&rgba(0xffffff, 1.0), None)?,
            wic: CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?,
            d2d,
            swap,
            fonts,
            glows,
            art: None,
            page: None,
            _composition: (composition, comp_target, visual),
        };
        overlay.clear()?;
        let _ = ShowWindow(hwnd, SW_SHOWNA);
        bring_to_front(hwnd);
        overlay.opened = Instant::now();
        Ok(overlay)
    }

    /// Whether the panel is still sliding in.
    pub fn moving(&self) -> bool {
        !self.settled
    }

    unsafe fn clear(&self) -> Result<()> {
        self.d2d.BeginDraw();
        self.d2d.Clear(None);
        self.d2d.EndDraw(None, None)?;
        self.swap.Present(0, DXGI_PRESENT(0)).ok()
    }

    fn picture(&self, bytes: &[u8]) -> Result<ID2D1Bitmap1> {
        // SAFETY: `bytes` outlives the decoder, as OnLoad reads it all here
        unsafe {
            let stream = self.wic.CreateStream()?;
            stream.InitializeFromMemory(bytes)?;
            let decoder = self.wic.CreateDecoderFromStream(&stream, std::ptr::null(), WICDecodeMetadataCacheOnLoad)?;
            let converted = self.wic.CreateFormatConverter()?;
            converted.Initialize(
                &decoder.GetFrame(0)?,
                &GUID_WICPixelFormat32bppPBGRA,
                WICBitmapDitherTypeNone,
                None,
                0.0,
                WICBitmapPaletteTypeCustom,
            )?;
            self.d2d.CreateBitmapFromWicBitmap(&converted, None)
        }
    }

    pub fn set_art(&mut self, bytes: &[u8]) {
        self.art = self.picture(bytes).ok();
    }

    /// Shows a page over the panel, or takes it away.
    pub fn set_page(&mut self, page: Option<(&Document, u32)>) -> Result<()> {
        self.page = None;
        if let Some((document, index)) = page {
            let (w, h) = self.size();
            self.page = Some(self.picture(&document.page(index, w * 0.94, h * 0.9)?)?);
        }
        Ok(())
    }

    fn size(&self) -> (f32, f32) {
        ((self.area.right - self.area.left) as f32, (self.area.bottom - self.area.top) as f32)
    }

    /// The item at a point of the window; Err outside the panel.
    pub fn item_at(&self, x: f32, y: f32, items: usize) -> std::result::Result<Option<usize>, ()> {
        let (x, y) = (x / self.scale, y / self.scale);
        let height = self.size().1 / self.scale;
        if !(MARGIN..MARGIN + WIDTH).contains(&x) || !(MARGIN..height - MARGIN).contains(&y) {
            return Err(());
        }
        let row = (y - MARGIN - LIST_TOP) / (ROW + GAP);
        let inside = row >= 0.0 && row.fract() < ROW / (ROW + GAP);
        Ok((inside && (row as usize) < items).then_some(row as usize))
    }

    unsafe fn text(&self, s: &str, font: &IDWriteTextFormat, r: D2D_RECT_F, rgb: u32, a: f32) {
        self.brush.SetColor(&rgba(rgb, a));
        self.d2d.DrawText(
            &wide(s),
            font,
            &r,
            &self.brush,
            D2D1_DRAW_TEXT_OPTIONS_CLIP,
            DWRITE_MEASURING_MODE_NATURAL,
        );
    }

    unsafe fn fill(&self, r: D2D_RECT_F, radius: f32, rgb: u32, a: f32) {
        self.brush.SetColor(&rgba(rgb, a));
        self.d2d.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: r, radiusX: radius, radiusY: radius }, &self.brush);
    }

    unsafe fn outline(&self, r: D2D_RECT_F, radius: f32, rgb: u32, a: f32) {
        self.brush.SetColor(&rgba(rgb, a));
        let r = D2D_RECT_F { left: r.left + 0.5, top: r.top + 0.5, right: r.right - 0.5, bottom: r.bottom - 0.5 };
        let r = D2D1_ROUNDED_RECT { rect: r, radiusX: radius, radiusY: radius };
        self.d2d.DrawRoundedRectangle(&r, &self.brush, 1.0, None);
    }

    /// A picture as large as fits in `r`, centered.
    unsafe fn fit(&self, bitmap: &ID2D1Bitmap1, r: D2D_RECT_F) {
        let size = bitmap.GetSize();
        let (w, h) = (r.right - r.left, r.bottom - r.top);
        let by = (w / size.width.max(1.0)).min(h / size.height.max(1.0));
        let (pw, ph) = (size.width * by, size.height * by);
        let to = rect(r.left + (w - pw) / 2.0, r.top + (h - ph) / 2.0, pw, ph);
        let smooth = D2D1_INTERPOLATION_MODE_HIGH_QUALITY_CUBIC;
        self.d2d.DrawBitmap(bitmap, Some(&to), 1.0, smooth, None, None);
    }

    pub fn draw(&mut self, view: &View) -> Result<()> {
        // Slides in from the left in a sixth of a second
        let t = (self.opened.elapsed().as_secs_f32() / 0.16).min(1.0);
        self.settled = t >= 1.0;
        let ease = 1.0 - (1.0 - t).powi(3);
        // SAFETY: draws on this thread with objects of this device
        unsafe {
            self.d2d.BeginDraw();
            self.d2d.Clear(Some(&rgba(0x000000, 0.45 * ease)));
            let scale = |x: f32| Matrix3x2 { M11: self.scale, M12: 0.0, M21: 0.0, M22: self.scale, M31: x, M32: 0.0 };
            self.d2d.SetTransform(&scale((ease - 1.0) * (WIDTH + MARGIN) * self.scale));
            let height = self.size().1 / self.scale - 2.0 * MARGIN;
            self.draw_panel(view, height);
            if view.page.is_some() {
                self.d2d.SetTransform(&scale(0.0));
                self.draw_page(view);
            }
            self.d2d.EndDraw(None, None)?;
            self.swap.Present(1, DXGI_PRESENT(0)).ok()
        }
    }

    unsafe fn draw_panel(&self, view: &View, height: f32) {
        let (x, y) = (MARGIN, MARGIN);
        let panel = rect(x, y, WIDTH, height);
        self.fill(panel, 26.0, 0x0c0a10, 0.95);
        for (brush, fx, fy) in &self.glows {
            brush.SetCenter(Vector2 { X: x + WIDTH * fx, Y: y + height * fy });
            self.d2d.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: panel, radiusX: 26.0, radiusY: 26.0 }, brush);
        }
        self.outline(panel, 26.0, 0xffffff, 0.14);

        let (left, inner) = (x + PAD, WIDTH - 2.0 * PAD);
        let now = GetLocalTime();
        self.text("Control Center", &self.fonts.small, rect(left, y + 18.0, inner, 24.0), 0xf3ede8, 0.6);
        let clock = format!("{:02}:{:02}", now.wHour, now.wMinute);
        self.text(&clock, &self.fonts.small, rect(left + inner - 42.0, y + 18.0, 48.0, 24.0), 0xf3ede8, 0.9);

        // The game: its picture, name, system and time played
        let card = rect(left, y + 54.0, inner, 256.0);
        self.fill(card, 18.0, 0xffffff, 0.055);
        self.outline(card, 18.0, 0xffffff, 0.08);
        let art = rect(card.left + 16.0, card.top + 14.0, inner - 32.0, 134.0);
        match &self.art {
            Some(bitmap) => self.fit(bitmap, art),
            None => {
                let middle = rect(art.left, art.top, art.right - art.left, 134.0);
                self.text("\u{E7FC}", &self.fonts.icon, middle, 0xffffff, 0.35);
            }
        }
        self.text(view.title, &self.fonts.title, rect(card.left + 16.0, card.top + 154.0, inner - 32.0, 66.0), 0xffffff, 1.0);
        let line = format!("{}   \u{2022}   Played {}", view.system, view.played);
        self.text(&line, &self.fonts.small, rect(card.left + 16.0, card.top + 222.0, inner - 32.0, 24.0), 0xf3ede8, 0.65);

        for (i, item) in view.panel.items.iter().enumerate() {
            let r = rect(left, y + LIST_TOP + i as f32 * (ROW + GAP), inner, ROW);
            self.draw_item(view, *item, i == view.panel.selected, r);
        }

        let foot = rect(left, y + height - 46.0, inner, 28.0);
        let note = view.note.unwrap_or("Game paused");
        self.text(note, &self.fonts.small, foot, 0xf3ede8, if view.note.is_some() { 0.95 } else { 0.5 });
    }

    unsafe fn draw_item(&self, view: &View, item: Item, selected: bool, r: D2D_RECT_F) {
        let quit = item == Item::Quit;
        let muted = view.volume.is_some_and(|(_, m)| m);
        let (icon, label) = match item {
            Item::Resume => ("\u{E768}", "Back to game"),
            Item::Manual => ("\u{E8A5}", "Manual"),
            Item::Map => ("\u{E707}", "Map"),
            Item::Screenshot => ("\u{E722}", "Take a screenshot"),
            Item::Volume => ("\u{E767}", "Volume"),
            Item::Mute => ("\u{E74F}", "Mute"),
            Item::Quit if view.panel.sure => ("\u{E7E8}", "Press again to quit"),
            Item::Quit => ("\u{E7E8}", "Quit game"),
        };
        // White when selected, as in RUA; red for quitting
        let ink = match (selected, quit) {
            (true, false) => {
                self.fill(r, 15.0, 0xf4f2f8, 1.0);
                0x14101a
            }
            (true, true) => {
                self.fill(r, 15.0, 0xff5d6c, 1.0);
                0xffffff
            }
            (false, _) => {
                self.fill(r, 15.0, if quit { 0xff5d6c } else { 0xffffff }, if quit { 0.10 } else { 0.055 });
                self.outline(r, 15.0, if quit { 0xff5d6c } else { 0xffffff }, if quit { 0.28 } else { 0.07 });
                if quit { 0xff9aa4 } else { 0xf3ede8 }
            }
        };
        self.text(icon, &self.fonts.icon, rect(r.left + 12.0, r.top, 36.0, ROW), ink, 1.0);
        self.text(label, &self.fonts.body, rect(r.left + 62.0, r.top, r.right - r.left - 80.0, ROW), ink, 1.0);
        match item {
            Item::Volume => {
                let level = view.volume.map_or(0, |(v, _)| v);
                let bar = rect(r.right - 236.0, r.top + ROW / 2.0 - 4.0, 164.0, 8.0);
                self.fill(bar, 4.0, ink, 0.18);
                if level > 0 {
                    let part = rect(bar.left, bar.top, (164.0 * level as f32 / 100.0).max(8.0), 8.0);
                    self.fill(part, 4.0, ink, if muted { 0.35 } else { 1.0 });
                }
                let number = view.volume.map_or("\u{2013}".to_string(), |(v, _)| v.to_string());
                self.text(&number, &self.fonts.body, rect(r.right - 56.0, r.top, 44.0, ROW), ink, 1.0);
            }
            Item::Mute => {
                let track = rect(r.right - 68.0, r.top + ROW / 2.0 - 14.0, 52.0, 28.0);
                self.fill(track, 14.0, if muted { 0x14b8a6 } else { ink }, if muted { 1.0 } else { 0.20 });
                let at = if muted { track.right - 25.0 } else { track.left + 3.0 };
                self.fill(rect(at, track.top + 3.0, 22.0, 22.0), 11.0, 0xffffff, 1.0);
            }
            _ => {}
        }
    }

    unsafe fn draw_page(&self, view: &View) {
        let (w, h) = (self.size().0 / self.scale, self.size().1 / self.scale);
        self.fill(rect(0.0, 0.0, w, h), 0.0, 0x0c0a10, 0.96);
        if let Some(bitmap) = &self.page {
            self.fit(bitmap, rect(w * 0.03, h * 0.02, w * 0.94, h * 0.90));
        }
        let (page, pages) = view.page.unwrap_or((0, 1));
        let line = match view.note {
            Some(note) => note.to_string(),
            None => format!("Page {} of {pages}", page + 1),
        };
        self.text(&line, &self.fonts.centered, rect(0.0, h * 0.935, w, 40.0), 0xf3ede8, 0.9);
    }

    /// Saves what the game shows, without the panel, as a PNG.
    pub fn screenshot(&self, game: Option<HWND>, file: &Path) -> Result<()> {
        // SAFETY: GDI objects are freed below, whatever happened between
        unsafe {
            self.clear()?;
            // Two refreshes: the panel is really gone from the screen
            DwmFlush()?;
            DwmFlush()?;
            // The game's window, or the whole screen when it fills it
            let mut r = self.area;
            if let Some(g) = game {
                let mut client = RECT::default();
                let mut corner = POINT::default();
                if GetClientRect(g, &mut client).is_ok() && ClientToScreen(g, &mut corner).as_bool() {
                    let left = corner.x.max(r.left);
                    let top = corner.y.max(r.top);
                    let right = (corner.x + client.right).min(r.right);
                    let bottom = (corner.y + client.bottom).min(r.bottom);
                    if right > left && bottom > top {
                        r = RECT { left, top, right, bottom };
                    }
                }
            }
            let (w, h) = (r.right - r.left, r.bottom - r.top);
            let screen = GetDC(None);
            let memory = CreateCompatibleDC(Some(screen));
            let bitmap = CreateCompatibleBitmap(screen, w, h);
            let old = SelectObject(memory, bitmap.into());
            let copied = BitBlt(memory, 0, 0, w, h, Some(screen), r.left, r.top, SRCCOPY);
            SelectObject(memory, old);
            let saved = copied.and_then(|_| self.save_png(bitmap, file));
            let _ = DeleteObject(bitmap.into());
            let _ = DeleteDC(memory);
            ReleaseDC(None, screen);
            saved
        }
    }

    unsafe fn save_png(&self, bitmap: HBITMAP, file: &Path) -> Result<()> {
        let source = self.wic.CreateBitmapFromHBITMAP(bitmap, HPALETTE::default(), WICBitmapIgnoreAlpha)?;
        let stream = self.wic.CreateStream()?;
        let name: Vec<u16> = wide(&file.to_string_lossy()).into_iter().chain([0]).collect();
        stream.InitializeFromFilename(PCWSTR(name.as_ptr()), GENERIC_WRITE.0)?;
        let encoder = self.wic.CreateEncoder(&GUID_ContainerFormatPng, std::ptr::null())?;
        encoder.Initialize(&stream, WICBitmapEncoderNoCache)?;
        let mut frame = None;
        encoder.CreateNewFrame(&mut frame, std::ptr::null_mut())?;
        let frame = frame.ok_or(E_FAIL)?;
        frame.Initialize(None)?;
        frame.WriteSource(&source, std::ptr::null())?;
        frame.Commit()?;
        encoder.Commit()
    }
}

impl Drop for Overlay {
    fn drop(&mut self) {
        // SAFETY: our own window, on its thread
        unsafe {
            let _ = DestroyWindow(self.hwnd);
        }
    }
}

/// "2026-12-25 09-41-07", for file names.
pub fn time_stamp() -> String {
    // SAFETY: only reads the clock
    let t = unsafe { GetLocalTime() };
    format!(
        "{:04}-{:02}-{:02} {:02}-{:02}-{:02}",
        t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond
    )
}
