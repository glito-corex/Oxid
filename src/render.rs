unsafe fn create_text_font(size:i32,family:Option<&str>,weight:i32,italic:bool,decoration:Option<&str>)->windows_sys::Win32::Graphics::Gdi::HFONT {
    let face_name:Vec<u16>=format!("{}\0",family.filter(|name|!name.is_empty()).unwrap_or("Segoe UI")).encode_utf16().collect();
    let underline=decoration==Some("underline");
    let strikeout=decoration==Some("line-through");
    CreateFontW(-size.max(16),0,0,0,weight.clamp(100,900),italic as u32,underline as u32,strikeout as u32,1,0,0,0,0,face_name.as_ptr())
}
unsafe fn measure_text_height(hdc:HDC,text:&str,width:i32,style:&Style)->i32 {
    let size=style.size.max(16);
    let mut wide:Vec<u16>=text.encode_utf16().collect();
    wide.push(0);
    let mut rect=windows_sys::Win32::Foundation::RECT { left:0,top:0,right:width.max(1),bottom:0 };
    let font=create_text_font(size,style.font_family.as_deref(),style.font_weight.unwrap_or(400),style.font_italic.unwrap_or(false),style.text_decoration.as_deref());
    let old_font=SelectObject(hdc,font as _);
    let old_spacing=SetTextCharacterExtra(hdc,style.letter_spacing.unwrap_or(0));
    let height=DrawTextW(hdc,wide.as_mut_ptr(),-1,&mut rect,DT_CALCRECT|DT_WORDBREAK|DT_NOPREFIX);
    SetTextCharacterExtra(hdc,old_spacing);
    SelectObject(hdc,old_font);
    windows_sys::Win32::Graphics::Gdi::DeleteObject(font as _);
    let natural=height.max(size.max(16));
    let line_height=style.line_height.map(|value|if value<=4.0 {(size as f32*value).round() as i32}else{value.round() as i32}).unwrap_or(size);
    let line_count=((natural+size-1)/size).max(1);
    natural+(line_height-size).max(0)*(line_count-1)+2
}
unsafe fn block_content_height(hdc:HDC,b:&Block,width:i32,height:i32)->i32 {
    let st=&b.style;
    let own_width=st.width.map(|value|value.resolve(width)).unwrap_or(width).max(1);
    let available=(own_width-st.padding*2).max(1);
    let natural_height=if let Some(image)=&b.image {
        image_render_size(image,st,width,height).1.max(1)+st.padding*2
    } else if !b.text.is_empty() {
        measure_text_height(hdc,&b.text,available,st)+8
    } else if st.display.as_deref()==Some("flex") && st.flex_direction.as_deref()!=Some("column") {
        let widths=flex_child_widths(b,available);
        b.children.iter().zip(widths.iter()).map(|(child,child_width)|{
            let mut item=child.clone();
            item.style.width=Some(PositionValue{value:*child_width as f32,percent:false});
            block_content_height(hdc,&item,*child_width,height)
        }).max().unwrap_or(0)
    } else {
        b.children.iter().map(|child| block_content_height(hdc,child,available,height)).sum::<i32>()
            + st.gap.saturating_mul(b.children.len().saturating_sub(1) as i32)
    };
    st.height.map(|value|value.resolve(height)).unwrap_or(natural_height).max(0)
}
fn flex_child_widths(parent:&Block,available_width:i32)->Vec<i32> {
    let count=parent.children.len();
    if count==0{return Vec::new();}
    let gap=parent.style.gap.saturating_mul(count.saturating_sub(1) as i32);
    let mut widths=vec![None;count];
    let mut fixed_total=0i32;
    let mut automatic_count=0usize;
    for (index,child) in parent.children.iter().enumerate(){
        if let Some(value)=child.style.width {
            let width=value.resolve(available_width).max(1);
            widths[index]=Some(width);
            fixed_total=fixed_total.saturating_add(width);
        }else{automatic_count+=1;}
    }
    let remaining=(available_width-gap-fixed_total).max(automatic_count as i32);
    let automatic_width=if automatic_count>0 {remaining/automatic_count as i32} else {0};
    let mut remainder=if automatic_count>0 {remaining%automatic_count as i32} else {0};
    widths.into_iter().map(|width|width.unwrap_or_else(||{
        let extra=if remainder>0 {remainder-=1;1}else{0};
        (automatic_width+extra).max(1)
    })).collect()
}

fn image_render_size(image:&ImageData,style:&Style,parent_width:i32,parent_height:i32)->(i32,i32) {
    let width=style.width.map(|value|value.resolve(parent_width)).filter(|value|*value>=0);
    let height=style.height.map(|value|value.resolve(parent_height)).filter(|value|*value>=0);
    match (width,height) {
        (Some(width),Some(height))=>(width,height),
        (Some(width),None)=>(width,(image.display_height as f64*width as f64/image.display_width.max(1) as f64).round() as i32),
        (None,Some(height))=>((image.display_width as f64*height as f64/image.display_height.max(1) as f64).round() as i32,height),
        (None,None)=>(image.display_width,image.display_height),
    }
}
unsafe fn draw_rounded_image(hdc:HDC,image:&ImageData,left:i32,top:i32,radius:i32)->bool {
    let cached=*image.rounded_bitmap.get_or_init(|| {
        let mut info:BITMAPINFO=std::mem::zeroed();
        info.bmiHeader.biSize=std::mem::size_of::<windows_sys::Win32::Graphics::Gdi::BITMAPINFOHEADER>() as u32;
        info.bmiHeader.biWidth=image.width;
        info.bmiHeader.biHeight=-image.height;
        info.bmiHeader.biPlanes=1;
        info.bmiHeader.biBitCount=32;
        info.bmiHeader.biCompression=BI_RGB;
        info.bmiHeader.biSizeImage=(image.width as u32).saturating_mul(image.height as u32).saturating_mul(4);
        let mut bits:*mut core::ffi::c_void=std::ptr::null_mut();
        let bitmap=CreateDIBSection(hdc,&info,DIB_RGB_COLORS,&mut bits,std::ptr::null_mut(),0);
        if bitmap.is_null() || bits.is_null() { return 0; }
        let byte_count=(image.width as usize).saturating_mul(image.height as usize).saturating_mul(4);
        std::ptr::copy_nonoverlapping(image.pixels.as_ptr(),bits as *mut u8,byte_count.min(image.pixels.len()));
        let output=std::slice::from_raw_parts_mut(bits as *mut u8,byte_count);
        let radius=(radius as f32).min(image.display_width as f32/2.0).min(image.display_height as f32/2.0);
        if radius>0.0 {
            const SAMPLES:f32=4.0;
            for source_y in 0..image.height {
                for source_x in 0..image.width {
                    let mut covered=0u32;
                    for sample_y in 0..4 {
                        for sample_x in 0..4 {
                            let px=(source_x as f32+(sample_x as f32+0.5)/SAMPLES)*image.display_width as f32/image.width as f32;
                            let py=(source_y as f32+(sample_y as f32+0.5)/SAMPLES)*image.display_height as f32/image.height as f32;
                            let center_x=if px<radius {radius} else if px>image.display_width as f32-radius {image.display_width as f32-radius} else {px};
                            let center_y=if py<radius {radius} else if py>image.display_height as f32-radius {image.display_height as f32-radius} else {py};
                            let in_corner=(px<radius || px>image.display_width as f32-radius) && (py<radius || py>image.display_height as f32-radius);
                            if !in_corner || (px-center_x).powi(2)+(py-center_y).powi(2)<=radius*radius { covered+=1; }
                        }
                    }
                    let index=((source_y*image.width+source_x)*4) as usize;
                    let coverage=(covered*255/16) as u8;
                    let alpha=((output[index+3] as u16*coverage as u16)/255) as u8;
                    output[index]=(output[index] as u16*alpha as u16/255) as u8;
                    output[index+1]=(output[index+1] as u16*alpha as u16/255) as u8;
                    output[index+2]=(output[index+2] as u16*alpha as u16/255) as u8;
                    output[index+3]=alpha;
                }
            }
        }
        bitmap as isize
    });
    if cached==0 { return false; }
    let memory_dc=CreateCompatibleDC(hdc);
    if memory_dc.is_null() { return false; }
    let bitmap=cached as windows_sys::Win32::Graphics::Gdi::HBITMAP;
    let previous=SelectObject(memory_dc,bitmap as _);
    let blend=BLENDFUNCTION { BlendOp:AC_SRC_OVER as u8, BlendFlags:0, SourceConstantAlpha:255, AlphaFormat:AC_SRC_ALPHA as u8 };
    let result=AlphaBlend(hdc,left,top,image.display_width,image.display_height,memory_dc,0,0,image.width,image.height,blend);
    SelectObject(memory_dc,previous);
    DeleteDC(memory_dc);
    result!=0
}

unsafe fn draw_block(hdc:HDC,b:&Block,x:&mut i32,y:&mut i32,width:i32,height:i32) {
    let st=&b.style;
    let absolute=st.position.as_deref()==Some("absolute");
    let relative=st.position.as_deref()==Some("relative");
    let margin_top=st.margin_top.unwrap_or(st.margin);
    let margin_right=st.margin_right.unwrap_or(st.margin);
    let margin_bottom=st.margin_bottom.unwrap_or(st.margin);
    let margin_left=st.margin_left.unwrap_or(st.margin);
    let block_width=st.width.map(|value|value.resolve(width)).unwrap_or((width-margin_left-margin_right).max(1)).max(1);
    if !absolute { *y+=margin_top; }
    let content_height=block_content_height(hdc,b,block_width,height);
    let top=if absolute {
        st.top.map(|value|value.resolve(height)).unwrap_or_else(||height-st.bottom.map(|value|value.resolve(height)).unwrap_or(0)-content_height)
    } else if relative {
        *y+st.top.map(|value|value.resolve(height)).unwrap_or(0)-st.bottom.map(|value|value.resolve(height)).unwrap_or(0)
    } else { *y };
    let image_size=b.image.as_ref().map(|image|image_render_size(image,st,width,height));
    let image_width=image_size.map(|size|size.0).unwrap_or(block_width);
    let left=if absolute {
        st.left.map(|value|value.resolve(width)).unwrap_or_else(||width-st.right.map(|value|value.resolve(width)).unwrap_or(0)-image_width)
    } else if relative {
        *x+margin_left+st.left.map(|value|value.resolve(width)).unwrap_or(0)-st.right.map(|value|value.resolve(width)).unwrap_or(0)
    } else { *x+margin_left };
    let right=(left+block_width+st.padding*2).max(left+1);
    if let Some(bg)=st.background {
        let brush=windows_sys::Win32::Graphics::Gdi::CreateSolidBrush(bg);
        let old_brush=SelectObject(hdc,brush as _);
        let old_pen=SelectObject(hdc,GetStockObject(8) as _);
        RoundRect(hdc,left,top,right,top+content_height+st.padding*2,st.radius*2,st.radius*2);
        SelectObject(hdc,old_pen);
        SelectObject(hdc,old_brush);
        windows_sys::Win32::Graphics::Gdi::DeleteObject(brush as _);
    }
    if st.border_style.as_deref()!=Some("none") && (st.border_width>0 || st.border_style.is_some()) {
        let pen_style=match st.border_style.as_deref(){Some("dashed")=>1,Some("dotted")=>2,_=>0};
        let pen=CreatePen(pen_style,st.border_width.max(1),st.border_color.unwrap_or(rgb(0,0,0)));
        if !pen.is_null() {
            let old_pen=SelectObject(hdc,pen as _);
            let old_brush=SelectObject(hdc,GetStockObject(5) as _);
            RoundRect(hdc,left,top,right,top+content_height+st.padding*2,st.radius*2,st.radius*2);
            SelectObject(hdc,old_brush);
            SelectObject(hdc,old_pen);
            windows_sys::Win32::Graphics::Gdi::DeleteObject(pen as _);
        }
    }
    if !absolute { *y+=st.padding; }
    let content_top=top+st.padding;
    if let Some(image)=&b.image {
        let mut bitmap_info:BITMAPINFO=std::mem::zeroed();
        bitmap_info.bmiHeader.biSize=std::mem::size_of::<windows_sys::Win32::Graphics::Gdi::BITMAPINFOHEADER>() as u32;
        bitmap_info.bmiHeader.biWidth=image.width;
        bitmap_info.bmiHeader.biHeight=-image.height;
        bitmap_info.bmiHeader.biPlanes=1;
        bitmap_info.bmiHeader.biBitCount=32;
        bitmap_info.bmiHeader.biCompression=BI_RGB;
        bitmap_info.bmiHeader.biSizeImage=(image.width as u32).saturating_mul(image.height as u32).saturating_mul(4);
        // HALFTONE utilise un filtrage de meilleure qualite lorsque l'image est redimensionnee.
        SetStretchBltMode(hdc,HALFTONE);
        SetBrushOrgEx(hdc,0,0,std::ptr::null_mut());
        let image_left=left+st.padding;
        let image_top=content_top;
        let (display_width,display_height)=image_size.unwrap_or((image.display_width,image.display_height));
        if st.radius>0 && display_width==image.display_width && display_height==image.display_height {
            if !draw_rounded_image(hdc,image,image_left,image_top,st.radius) {
                StretchDIBits(hdc,image_left,image_top,display_width,display_height,0,0,image.width,image.height,image.pixels.as_ptr() as *const _,&bitmap_info,DIB_RGB_COLORS,SRCCOPY);
            }
        } else {
            StretchDIBits(hdc,image_left,image_top,display_width,display_height,0,0,image.width,image.height,image.pixels.as_ptr() as *const _,&bitmap_info,DIB_RGB_COLORS,SRCCOPY);
        }
        if !absolute { *y+=display_height; }
    } else if !b.text.is_empty() {
        let old=SetTextColor(hdc,st.color.unwrap_or(rgb(35,35,35)));
        let old_mode=SetBkMode(hdc,TRANSPARENT as i32);
        let mut wide:Vec<u16>=b.text.encode_utf16().collect();
        wide.push(0);
        let font=create_text_font(st.size.max(16),st.font_family.as_deref(),st.font_weight.unwrap_or(400),st.font_italic.unwrap_or(false),st.text_decoration.as_deref());
        let text_font=SelectObject(hdc,font as _);
        let old_spacing=SetTextCharacterExtra(hdc,st.letter_spacing.unwrap_or(0));
        let mut text_rect=windows_sys::Win32::Foundation::RECT {
            left:left+st.padding,
            top:*y,
            right:(left+block_width+st.padding).max(left+st.padding+1),
            bottom:*y+content_height+4,
        };
        let alignment=match st.text_align.as_deref(){Some("center")=>1,Some("right")=>2,_=>0};
        DrawTextW(hdc,wide.as_mut_ptr(),-1,&mut text_rect,DT_WORDBREAK|DT_NOPREFIX|alignment);
        if st.text_decoration.as_deref()==Some("overline") {
            let line_y=text_rect.top+2;
            MoveToEx(hdc,text_rect.left,line_y,std::ptr::null_mut());
            LineTo(hdc,text_rect.right,line_y);
        }
        SetTextCharacterExtra(hdc,old_spacing);
        SelectObject(hdc,text_font);
        windows_sys::Win32::Graphics::Gdi::DeleteObject(font as _);
        SetBkMode(hdc,old_mode);
        SetTextColor(hdc,old);
        *y+=content_height;
    } else if st.display.as_deref()==Some("flex") && st.flex_direction.as_deref()!=Some("column") {
        let child_width=(block_width-st.padding*2).max(1);
        let widths=flex_child_widths(b,child_width);
        let base_gap=st.gap;
        let used_width=widths.iter().sum::<i32>()+base_gap.saturating_mul(widths.len().saturating_sub(1) as i32);
        let free_space=(child_width-used_width).max(0);
        let justify=st.justify_content.as_deref().unwrap_or("flex-start");
        let (mut cursor,extra_gap)=match justify {
            "center"=>(free_space/2,0),
            "flex-end"=>(free_space,0),
            "space-between" if widths.len()>1=>(0,free_space/(widths.len() as i32-1)),
            "space-around" if !widths.is_empty()=>(free_space/(widths.len() as i32*2),free_space/widths.len() as i32),
            "space-evenly" if !widths.is_empty()=>(free_space/(widths.len() as i32+1),free_space/(widths.len() as i32+1)),
            _=>(0,0),
        };
        for (child,assigned_width) in b.children.iter().zip(widths.iter()) {
            let mut item=child.clone();
            item.style.width=Some(PositionValue{value:*assigned_width as f32,percent:false});
            let child_height=block_content_height(hdc,&item,*assigned_width,height);
            let cross_space=(content_height-child_height).max(0);
            let cross_offset=match st.align_items.as_deref().unwrap_or("stretch") {
                "center"=>cross_space/2,
                "flex-end"=>cross_space,
                _=>0,
            };
            let mut child_x=left+st.padding+cursor;
            let mut child_y=content_top+cross_offset;
            draw_block(hdc,&item,&mut child_x,&mut child_y,*assigned_width,height);
            cursor+=*assigned_width+base_gap+extra_gap;
        }
        if !absolute { *y=content_top+content_height; }
    } else {
        let mut child_x=left+st.padding;
        let child_width=(block_width-st.padding*2).max(1);
        for (index,child) in b.children.iter().enumerate() {
            draw_block(hdc,child,&mut child_x,y,child_width,height);
            if st.display.as_deref()==Some("flex") && index+1<b.children.len() { *y+=st.gap; }
        }
    }
    if !absolute {
        if st.height.is_some() {
            *y=(*y).max(top+content_height+st.padding*2);
        }
        *y+=st.padding+margin_bottom+4;
    }
}
fn first_page_background(b:&Block)->Option<u32> {
    if let Some(color)=b.style.background { return Some(color); }
    for child in &b.children { if let Some(color)=first_page_background(child) { return Some(color); } }
    None
}
