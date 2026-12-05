use cssparser::{Parser, ParserInput, ToCss, Token};
use html5ever::{parse_document, tendril::TendrilSink};
use markup5ever_rcdom::{Handle, NodeData, RcDom};
use std::{
    ffi::CString,
    fs,
    path::{Path, PathBuf},
    sync::OnceLock,
    thread,
    time::Duration,
};

use windows_sys::Win32::{
    Foundation::{HWND, LPARAM, LRESULT, WPARAM},
    Graphics::Gdi::{
        AlphaBlend, BeginPaint, CreateCompatibleDC, CreateDIBSection, CreateFontW, CreatePen,
        DeleteDC, DrawTextW, EndPaint, FillRect, GetStockObject, LineTo, MoveToEx, RoundRect,
        SelectObject, SetBkMode, SetBrushOrgEx, SetStretchBltMode, SetTextCharacterExtra,
        SetTextColor, StretchDIBits, AC_SRC_ALPHA, AC_SRC_OVER, BITMAPINFO, BI_RGB, BLENDFUNCTION,
        DIB_RGB_COLORS, DT_CALCRECT, DT_NOPREFIX, DT_WORDBREAK, HALFTONE, HBRUSH, HDC, PAINTSTRUCT,
        SRCCOPY, TRANSPARENT, WHITE_BRUSH,
    },
    System::LibraryLoader::GetModuleHandleW,
    UI::WindowsAndMessaging::*,
};

include!("config.rs");
include!("style.rs");
include!("document.rs");
include!("watcher.rs");
include!("page.rs");
include!("render.rs");
include!("window.rs");

fn main() {
    println!("========== RustHtmlEngine DEBUG ==========");
    println!("[APP] Demarrage du moteur Win32 + GDI");
    unsafe {
        let config = load_window_config();
        let _ = WINDOW_CONFIG.set(config);
        let hotbar = load_hotbar_design();
        let _ = HOTBAR.set(hotbar);
        let instance = GetModuleHandleW(std::ptr::null());
        let class: Vec<u16> = "RustHtmlEngineWindow\0".encode_utf16().collect();
        let wc = WNDCLASSW {
            style: CS_HREDRAW | CS_VREDRAW,
            lpfnWndProc: Some(wndproc),
            hInstance: instance,
            lpszClassName: class.as_ptr(),
            hCursor: LoadCursorW(std::ptr::null_mut(), IDC_ARROW),
            hbrBackground: GetStockObject(WHITE_BRUSH) as _,
            ..std::mem::zeroed()
        };
        RegisterClassW(&wc);
        let window_title = load_window_title();
        println!("[HTML] Titre de la fenetre: {window_title}");
        let title: Vec<u16> = (window_title + "\0").encode_utf16().collect();
        let window_style = if config.show_title_bar {
            WS_OVERLAPPEDWINDOW | WS_VISIBLE
        } else {
            WS_POPUP | WS_THICKFRAME | WS_VISIBLE
        };
        let hwnd = CreateWindowExW(
            0,
            class.as_ptr(),
            title.as_ptr(),
            window_style,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            config.width,
            config.height,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            instance,
            std::ptr::null(),
        );
        println!("[WIN32] CreateWindowExW => HWND={hwnd:p}");
        start_file_watcher();
        let mut msg: MSG = std::mem::zeroed();
        while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}
