#[derive(Clone, Default)]
struct Style {
    color: Option<u32>, background: Option<u32>, size: i32,
    font_family: Option<String>, font_weight: Option<i32>, text_align: Option<String>,
    font_italic: Option<bool>, text_decoration: Option<String>, line_height: Option<f32>, letter_spacing: Option<i32>,
    border_color: Option<u32>, border_width: i32, border_style: Option<String>,
    display: Option<String>, flex_direction: Option<String>, justify_content: Option<String>, align_items: Option<String>, gap: i32,
    margin: i32, padding: i32, radius: i32,
    width: Option<PositionValue>, height: Option<PositionValue>,
    margin_top: Option<i32>, margin_right: Option<i32>, margin_bottom: Option<i32>, margin_left: Option<i32>,
    position: Option<String>, top: Option<PositionValue>, right: Option<PositionValue>, bottom: Option<PositionValue>, left: Option<PositionValue>,
}
#[derive(Clone)]
struct ImageData { pixels: Vec<u8>, width: i32, height: i32, display_width: i32, display_height: i32, rounded_bitmap: std::sync::Arc<OnceLock<isize>> }

type DecodeImageFn = unsafe extern "C" fn(*const i8, *mut u32, *mut u32, *mut usize) -> *mut u8;
type FreeImageFn = unsafe extern "C" fn(*mut u8, usize);
struct ImageDecoderApi {
    _library: libloading::Library,
    decode: DecodeImageFn,
    free: FreeImageFn,
}
static IMAGE_DECODER: OnceLock<Option<ImageDecoderApi>> = OnceLock::new();

fn image_decoder_api() -> Option<&'static ImageDecoderApi> {
    IMAGE_DECODER.get_or_init(|| unsafe {
        let executable_dir = std::env::current_exe().ok()?.parent()?.to_path_buf();
        let dll_path = executable_dir.join("image_decoder.dll");
        match libloading::Library::new(&dll_path) {
            Ok(library) => {
                let decode = *library.get::<DecodeImageFn>(b"decode_image\0").ok()?;
                let free = *library.get::<FreeImageFn>(b"free_image_buffer\0").ok()?;
                println!("[IMG] DLL de décodage chargée : {}", dll_path.display());
                Some(ImageDecoderApi { _library: library, decode, free })
            },
            Err(error) => {
                eprintln!("[IMG][ERREUR] DLL introuvable ou impossible à charger ({}): {error}", dll_path.display());
                None
            }
        }
    }).as_ref()
}

#[derive(Clone)]
struct Block { text: String, style: Style, children: Vec<Block>, image: Option<ImageData> }
static PAGE: OnceLock<Block> = OnceLock::new();

fn rgb(r:u8,g:u8,b:u8)->u32 { (r as u32)|((g as u32)<<8)|((b as u32)<<16) }
fn parse_color(value:&str)->Option<u32> {
    let v=value.trim().to_lowercase();
    if v=="transparent" { return None; }
    let named=match v.as_str() {
        "black"=>Some((0,0,0)), "white"=>Some((255,255,255)),
        "red"=>Some((220,40,40)), "blue"=>Some((40,90,220)),
        "green"=>Some((30,150,80)), "gray"|"grey"=>Some((128,128,128)),
        "purple"=>Some((130,70,190)), _=>None
    };
    if let Some((r,g,b))=named{return Some(rgb(r,g,b))}
    let h=v.strip_prefix('#')?;
    if h.len()==6 {let n=u32::from_str_radix(h,16).ok()?;return Some(rgb((n>>16) as u8,(n>>8) as u8,n as u8))}
    None
}
fn apply_declarations(style:&mut Style,source:&str) {
    let mut input=ParserInput::new(source); let mut p=Parser::new(&mut input);
    while !p.is_exhausted() {
        let property=match p.next() {
            Ok(Token::Ident(s))=>s.to_string().to_lowercase(),
            _=>{let _=p.next_including_whitespace_and_comments();continue}
        };
        if p.expect_colon().is_err(){continue}
        let mut value=String::new();
        while let Ok(t)=p.next(){if matches!(t,Token::Semicolon){break}value.push_str(&t.to_css_string())}
        let v=value.trim();
        match property.as_str() {
            "color"=>style.color=parse_color(v),
            "background"|"background-color"=>style.background=parse_color(v),
            "font-size"=>style.size=v.trim_end_matches("px").parse().unwrap_or(0).clamp(8,72),
            "font-family"=>style.font_family=Some(v.split(',').next().unwrap_or("Segoe UI").trim().trim_matches('"').to_string()),
            "font-weight"=>style.font_weight=Some(match v.to_lowercase().as_str() { "normal"=>400, "bold"=>700, "bolder"=>900, "lighter"=>300, _=>v.parse::<i32>().unwrap_or(400).clamp(100,900) }),
            "text-align"=>{let align=v.to_lowercase();if matches!(align.as_str(),"left"|"center"|"right"){style.text_align=Some(align)} },
            "font-style"=>{let value=v.to_lowercase();if matches!(value.as_str(),"normal"|"italic"|"oblique"){style.font_italic=Some(value!="normal")}},
            "text-decoration"=>{let value=v.to_lowercase();if matches!(value.as_str(),"none"|"underline"|"overline"|"line-through"){style.text_decoration=Some(value)}},
            "line-height"=>{let value=v.trim_end_matches("px").parse::<f32>().ok();style.line_height=value.filter(|n|*n>0.0&&*n<500.0)},
            "letter-spacing"=>style.letter_spacing=Some(v.trim_end_matches("px").parse::<i32>().unwrap_or(0).clamp(-20,100)),
            "border-color"=>style.border_color=parse_color(v),
            "border-width"=>style.border_width=v.trim_end_matches("px").parse::<i32>().unwrap_or(0).clamp(0,30),
            "border-style"=>{let value=v.to_lowercase();if matches!(value.as_str(),"none"|"solid"|"dashed"|"dotted"){style.border_style=Some(value)}},
            "border"=>{for part in v.split_whitespace(){if let Some(value)=part.strip_suffix("px").and_then(|n|n.parse::<i32>().ok()){style.border_width=value.clamp(0,30)}else if matches!(part,"none"|"solid"|"dashed"|"dotted"){style.border_style=Some(part.to_string())}else if let Some(color)=parse_color(part){style.border_color=Some(color)}}},
            "display"=>{let value=v.to_lowercase();if matches!(value.as_str(),"flex"|"block"|"none"){style.display=Some(value)}},
            "flex-direction"=>{let value=v.to_lowercase();if matches!(value.as_str(),"row"|"column"){style.flex_direction=Some(value)}},
            "justify-content"=>{let value=v.to_lowercase();if matches!(value.as_str(),"flex-start"|"center"|"flex-end"|"space-between"|"space-around"|"space-evenly"){style.justify_content=Some(value)}},
            "align-items"=>{let value=v.to_lowercase();if matches!(value.as_str(),"stretch"|"flex-start"|"center"|"flex-end"){style.align_items=Some(value)}},
            "gap"|"column-gap"|"row-gap"=>style.gap=v.trim_end_matches("px").parse::<i32>().unwrap_or(0).clamp(0,500),
            "margin"=>style.margin=v.trim_end_matches("px").parse().unwrap_or(0).clamp(-10000,10000),
            "margin-top"=>style.margin_top=Some(v.trim_end_matches("px").parse().unwrap_or(0).clamp(-10000,10000)),
            "margin-right"=>style.margin_right=Some(v.trim_end_matches("px").parse().unwrap_or(0).clamp(-10000,10000)),
            "margin-bottom"=>style.margin_bottom=Some(v.trim_end_matches("px").parse().unwrap_or(0).clamp(-10000,10000)),
            "margin-left"=>style.margin_left=Some(v.trim_end_matches("px").parse().unwrap_or(0).clamp(-10000,10000)),
            "position"=>style.position=Some(v.to_lowercase()),
            "top"=>style.top=Some(parse_position_value(v)),
            "right"=>style.right=Some(parse_position_value(v)),
            "bottom"=>style.bottom=Some(parse_position_value(v)),
            "left"=>style.left=Some(parse_position_value(v)),
            "width"=>style.width=Some(parse_position_value(v)),
            "height"=>style.height=Some(parse_position_value(v)),
            "padding"=>style.padding=v.trim_end_matches("px").parse().unwrap_or(0).clamp(0,80),
            "border-radius"=>style.radius=v.trim_end_matches("px").parse().unwrap_or(0).clamp(0,40),
            _=>{}
        }
    }
}
fn css_rules(css:&str)->Vec<(String,Style)> {
    let mut result=Vec::new();let mut rest=css;
    while let Some(open)=rest.find('{') {
        let selector=rest[..open].trim().to_string();
        if let Some(close)=rest[open+1..].find('}') {
            let mut style=Style::default();
            apply_declarations(&mut style,&rest[open+1..open+1+close]);
            result.push((selector,style));rest=&rest[open+2+close..];
        }else{break}
    }
    result
}
fn merge(a:&mut Style,b:&Style) {
    if b.color.is_some(){a.color=b.color}
    if b.background.is_some(){a.background=b.background}
    if b.size>0{a.size=b.size}
    if b.font_family.is_some(){a.font_family=b.font_family.clone()}
    if b.font_weight.is_some(){a.font_weight=b.font_weight}
    if b.text_align.is_some(){a.text_align=b.text_align.clone()}
    if b.font_italic.is_some(){a.font_italic=b.font_italic}
    if b.text_decoration.is_some(){a.text_decoration=b.text_decoration.clone()}
    if b.line_height.is_some(){a.line_height=b.line_height}
    if b.letter_spacing.is_some(){a.letter_spacing=b.letter_spacing}
    if b.border_color.is_some(){a.border_color=b.border_color}
    if b.border_width>0{a.border_width=b.border_width}
    if b.border_style.is_some(){a.border_style=b.border_style.clone()}
    if b.display.is_some(){a.display=b.display.clone()}
    if b.flex_direction.is_some(){a.flex_direction=b.flex_direction.clone()}
    if b.justify_content.is_some(){a.justify_content=b.justify_content.clone()}
    if b.align_items.is_some(){a.align_items=b.align_items.clone()}
    if b.gap>0{a.gap=b.gap}
    if b.margin!=0{a.margin=b.margin}
    if b.padding>0{a.padding=b.padding}
    if b.radius>0{a.radius=b.radius}
    if b.width.is_some(){a.width=b.width}
    if b.height.is_some(){a.height=b.height}
    if b.margin_top.is_some(){a.margin_top=b.margin_top}
    if b.margin_right.is_some(){a.margin_right=b.margin_right}
    if b.margin_bottom.is_some(){a.margin_bottom=b.margin_bottom}
    if b.margin_left.is_some(){a.margin_left=b.margin_left}
    if b.position.is_some(){a.position=b.position.clone()}
    if b.top.is_some(){a.top=b.top}
    if b.right.is_some(){a.right=b.right}
    if b.bottom.is_some(){a.bottom=b.bottom}
    if b.left.is_some(){a.left=b.left}
}
