fn attr(handle:&Handle,key:&str)->String {
    if let NodeData::Element{attrs,..}=&handle.data {
        for a in attrs.borrow().iter(){if a.name.local.as_ref()==key{return a.value.to_string()}}
    }
    String::new()
}
fn node_to_block(node:&Handle,rules:&[(String,Style)],inherited:&Style,base_dir:&Path)->Option<Block> {
    // Les proprietes typographiques sont heritees. Les proprietes de boite
    // (background, margin, padding, radius) restent propres a chaque element.
    let mut style=Style::default();
    style.color=inherited.color;
    style.size=inherited.size;
    style.font_family=inherited.font_family.clone();
    style.font_weight=inherited.font_weight;
    style.text_align=inherited.text_align.clone();
    style.font_italic=inherited.font_italic;
    style.text_decoration=inherited.text_decoration.clone();
    style.line_height=inherited.line_height;
    style.letter_spacing=inherited.letter_spacing;
    let tag=if let NodeData::Element{name,..}=&node.data{name.local.to_string()}else{String::new()};
    let id=attr(node,"id");let class=attr(node,"class");
    for (selector,s) in rules {
        let q=selector.trim();
        if q==tag||(!id.is_empty()&&q==format!("#{id}"))||
            class.split_whitespace().any(|c|q==format!(".{c}")){merge(&mut style,s)}
    }
    let inline=attr(node,"style");if !inline.is_empty(){apply_declarations(&mut style,&inline)}
    if style.display.as_deref()==Some("none"){return None;}
    if let NodeData::Text{contents}=&node.data {
        let text=contents.borrow().to_string();
        if text.trim().is_empty(){return None}
        return Some(Block{text,style,children:vec![],image:None})
    }
    if tag=="head"||tag=="style"||tag=="script"||tag=="title"{return None}
    if tag=="img" {
        let source=attr(node,"src");
        let alt=attr(node,"alt");
        let candidate=PathBuf::from(&source);
        let image_path=if candidate.is_absolute(){candidate}else{base_dir.join(candidate)};
        let Some(decoder)=image_decoder_api() else {
            if !alt.is_empty(){return Some(Block{text:alt,style,children:vec![],image:None});}
            return None;
        };
        let path_text=image_path.to_string_lossy();
        let Ok(path_c)=CString::new(path_text.as_bytes()) else { return None; };
        let mut original_width=0u32;
        let mut original_height=0u32;
        let mut byte_length=0usize;
        let buffer=unsafe {(decoder.decode)(path_c.as_ptr(),&mut original_width,&mut original_height,&mut byte_length)};
        if buffer.is_null() || original_width==0 || original_height==0 {
            eprintln!("[IMG][ERREUR] Impossible de décoder {}",image_path.display());
            if !alt.is_empty(){return Some(Block{text:alt,style,children:vec![],image:None});}
            return None;
        }
        if byte_length==0 { unsafe {(decoder.free)(buffer,byte_length);} return None; }
        let pixels=unsafe {
            let copied=std::slice::from_raw_parts(buffer,byte_length).to_vec();
            (decoder.free)(buffer,byte_length);
            copied
        };
        let original_width=original_width as i32;
        let original_height=original_height as i32;
        let requested_width=attr(node,"width").parse::<i32>().ok().filter(|value|*value>0);
        let requested_height=attr(node,"height").parse::<i32>().ok().filter(|value|*value>0);
        let (display_width,display_height)=match (requested_width,requested_height) {
            (Some(width),Some(height))=>(width,height),
            (Some(width),None)=>(width,(original_height as f64*width as f64/original_width.max(1) as f64).round() as i32),
            (None,Some(height))=>((original_width as f64*height as f64/original_height.max(1) as f64).round() as i32,height),
            (None,None)=>(original_width,original_height),
        };
        return Some(Block{text:String::new(),style,children:vec![],image:Some(ImageData{pixels,width:original_width,height:original_height,display_width,display_height,rounded_bitmap:std::sync::Arc::new(OnceLock::new())})});
    }
    let mut children=Vec::new();
    for child in node.children.borrow().iter(){if let Some(b)=node_to_block(child,rules,&style,base_dir){children.push(b)}}
    if children.is_empty() && style.width.is_none() && style.height.is_none() && style.background.is_none(){return None}
    Some(Block{text:String::new(),style,children,image:None})
}
fn find_html_file()->Option<PathBuf> {
    let path=std::env::current_dir().ok()?.join("dist").join("index.html");
    path.is_file().then_some(path)
}
fn extract_title_text(node:&Handle,inside_title:bool,out:&mut String) {
    match &node.data {
        NodeData::Element{name,..} => {
            let is_title=name.local.as_ref()=="title";
            if is_title { for child in node.children.borrow().iter() { extract_title_text(child,true,out); } }
            else if inside_title { for child in node.children.borrow().iter() { extract_title_text(child,true,out); } }
        },
        NodeData::Text{contents} if inside_title => out.push_str(&contents.borrow()),
        _=>{}
    }
}
fn load_window_title()->String {
    let Some(path)=find_html_file() else { return String::new(); };
    let Ok(source)=fs::read_to_string(path) else { return String::new(); };
    let dom=parse_document(RcDom::default(),Default::default()).one(source);
    let mut title=String::new();
    fn search_title(node:&Handle,out:&mut String)->bool {
        if let NodeData::Element{name,..}=&node.data {
            if name.local.as_ref()=="title" {
                extract_title_text(node,true,out);
                return true;
            }
        }
        for child in node.children.borrow().iter() { if search_title(child,out) { return true; } }
        false
    }
    search_title(&dom.document,&mut title);
    let title=title.trim().to_string();
    title
}
fn count_dom(node:&Handle,element_count:&mut usize,text_count:&mut usize) {
    match &node.data {
        NodeData::Element{..}=>*element_count+=1,
        NodeData::Text{contents}=>if !contents.borrow().trim().is_empty(){*text_count+=1},
        _=>{}
    }
    for child in node.children.borrow().iter(){count_dom(child,element_count,text_count)}
}
