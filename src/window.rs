unsafe extern "system" fn wndproc(hwnd:HWND,msg:u32,w:WPARAM,l:LPARAM)->LRESULT {
    match msg {
        WM_GETMINMAXINFO=>{
            if let Some(config)=WINDOW_CONFIG.get() {
                let info=&mut *(l as *mut MINMAXINFO);
                info.ptMinTrackSize.x=config.min_width;
                info.ptMinTrackSize.y=config.min_height;
                if config.max_width>0 { info.ptMaxTrackSize.x=config.max_width; }
                if config.max_height>0 { info.ptMaxTrackSize.y=config.max_height; }
            }
            0
        },
        WM_LBUTTONDOWN=>{
            if let Some(bar)=HOTBAR.get() {
                let mouse_x=(l as u32 & 0xffff) as i32;
                let mouse_y=((l as u32 >> 16) & 0xffff) as i16 as i32;
                let mut client=std::mem::zeroed();
                GetClientRect(hwnd,&mut client);
                let bar_top=bar.resolve_top(client.bottom);
                let bar_left=bar.left.resolve(client.right);
                if mouse_y>=bar_top && mouse_y<bar_top+bar.height &&
                    mouse_x>=bar_left && mouse_x<bar_left+client.right {
                    let mut button_left=bar_left+client.right-(bar.buttons.len() as i32*44);
                    for button in &bar.buttons {
                        if mouse_x>=button_left && mouse_x<button_left+44 {
                            match button.action.as_str() {
                                "close"=>{PostMessageW(hwnd,WM_CLOSE,0,0);},
                                "min"=>{ShowWindow(hwnd,SW_MINIMIZE);},
                                "max"=>{if IsZoomed(hwnd)!=0 {ShowWindow(hwnd,SW_RESTORE);} else {ShowWindow(hwnd,SW_MAXIMIZE);}},
                                _=>{}
                            }
                            return 0;
                        }
                        button_left+=44;
                    }
                    windows_sys::Win32::UI::Input::KeyboardAndMouse::ReleaseCapture();
                    SendMessageW(hwnd,WM_NCLBUTTONDOWN,HTCAPTION as WPARAM,0);
                    return 0;
                }
            }
            DefWindowProcW(hwnd,msg,w,l)
        },
        WM_PAINT=>{
            let mut ps:PAINTSTRUCT=std::mem::zeroed();let h=BeginPaint(hwnd,&mut ps);
            let mut rect=std::mem::zeroed();GetClientRect(hwnd,&mut rect);
            let page=PAGE.get_or_init(load_page);
            if let Some(color)=first_page_background(page) {
                let brush=windows_sys::Win32::Graphics::Gdi::CreateSolidBrush(color);
                let page_rect=windows_sys::Win32::Foundation::RECT {left:0,top:0,right:rect.right,bottom:rect.bottom};
                FillRect(h,&page_rect,brush as HBRUSH);
                windows_sys::Win32::Graphics::Gdi::DeleteObject(brush as _);
            } else {
                let page_rect=windows_sys::Win32::Foundation::RECT {left:0,top:0,right:rect.right,bottom:rect.bottom};
                FillRect(h,&page_rect,GetStockObject(WHITE_BRUSH) as HBRUSH);
            }
            let mut x=24;let mut y=24;draw_block(h,page,&mut x,&mut y,rect.right,rect.bottom);
            if let Some(bar)=HOTBAR.get() {
                if bar.height>0 {
                    let bar_top=bar.resolve_top(rect.bottom);
                    let bar_left=bar.left.resolve(rect.right);
                    let bar_rect=windows_sys::Win32::Foundation::RECT {left:bar_left,top:bar_top,right:bar_left+rect.right,bottom:bar_top+bar.height};
                    if let Some(background)=bar.background {
                        let bar_brush=windows_sys::Win32::Graphics::Gdi::CreateSolidBrush(background);
                        FillRect(h,&bar_rect,bar_brush as HBRUSH);
                        windows_sys::Win32::Graphics::Gdi::DeleteObject(bar_brush as _);
                    }
                    let mut button_left=bar_left+rect.right-(bar.buttons.len() as i32*48);
                    for button in &bar.buttons {
                        let button_rect=windows_sys::Win32::Foundation::RECT {
                            left:button_left+5, top:bar_top+4,
                            right:button_left+43, bottom:bar_top+bar.height-4
                        };
                        let button_brush=windows_sys::Win32::Graphics::Gdi::CreateSolidBrush(rgb(38,38,42));
                        let button_pen=windows_sys::Win32::Graphics::Gdi::CreatePen(0,1,rgb(75,75,82));
                        let old_brush=SelectObject(h,button_brush as _);
                        let old_pen=SelectObject(h,button_pen as _);
                        RoundRect(h,button_rect.left,button_rect.top,button_rect.right,button_rect.bottom,10,10);
                        SelectObject(h,old_pen);
                        SelectObject(h,old_brush);
                        windows_sys::Win32::Graphics::Gdi::DeleteObject(button_pen as _);
                        windows_sys::Win32::Graphics::Gdi::DeleteObject(button_brush as _);

                        let mut label:Vec<u16>=button.label.encode_utf16().collect();
                        label.push(0);
                        let mut text_rect=windows_sys::Win32::Foundation::RECT {
                            left:button_rect.left, top:button_rect.top,
                            right:button_rect.right, bottom:button_rect.bottom
                        };
                        SetTextColor(h,match button.action.as_str() {
                            "close"=>rgb(255,105,105),
                            _=>rgb(238,238,242)
                        });
                        SetBkMode(h,TRANSPARENT as i32);
                        DrawTextW(h,label.as_mut_ptr(),-1,&mut text_rect,0x20|0x01|0x04|DT_NOPREFIX);
                        button_left+=48;
                    }
                }
            }
            EndPaint(hwnd,&ps);0
        },
        WM_DESTROY=>{PostQuitMessage(0);0},
        _=>DefWindowProcW(hwnd,msg,w,l)
    }
}
