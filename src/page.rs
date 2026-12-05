fn load_page()->Block {
    let cwd=std::env::current_dir().unwrap_or_default();
    let html_path=find_html_file();
    println!("[HTML] Current directory: {}",cwd.display());
    let html=match &html_path {
        Some(path)=>{
            println!("[HTML] Fichier charge: {}",path.display());
            match fs::read_to_string(path) {
                Ok(source)=>{println!("[HTML] Taille: {} octets",source.len());source},
                Err(error)=>{eprintln!("[HTML][ERREUR] Lecture impossible: {error}");String::new()}
            }
        },
        None=>{
            eprintln!("[HTML][ERREUR] index.html introuvable. Utilisation du HTML de secours.");
            "<h1>Rust HTML Engine</h1><p>index.html introuvable</p>".into()
        }
    };
    let dom=parse_document(RcDom::default(),Default::default()).one(html);
    let mut element_count=0;let mut text_count=0;
    count_dom(&dom.document,&mut element_count,&mut text_count);
    println!("[HTML] DOM: {element_count} elements, {text_count} noeuds texte non vides");

    let mut css=String::new();
    fn collect_css(node:&Handle,out:&mut String,base_dir:&std::path::Path) {
        if let NodeData::Element{name,..}=&node.data {
            match name.local.as_ref() {
                "style" => {
                    for child in node.children.borrow().iter() {
                        if let NodeData::Text{contents}=&child.data {
                            out.push_str(&contents.borrow());
                            out.push('\n');
                        }
                    }
                },
                "link" => {
                    let rel=attr(node,"rel");
                    let href=attr(node,"href");
                    if rel.split_whitespace().any(|part|part.eq_ignore_ascii_case("stylesheet")) && !href.is_empty() {
                        let css_path=std::path::PathBuf::from(&href);
                        let resolved=if css_path.is_absolute(){css_path}else{base_dir.join(css_path)};
                        match fs::read_to_string(&resolved) {
                            Ok(source)=>{
                                println!("[CSS] Fichier externe charge: {}",resolved.display());
                                out.push_str(&source);
                                out.push('\n');
                            },
                            Err(error)=>eprintln!("[CSS][ERREUR] Impossible de lire {}: {error}",resolved.display())
                        }
                    }
                },
                _=>{}
            }
        }
        for child in node.children.borrow().iter() {
            collect_css(child,out,base_dir);
        }
    }
    let base_dir=html_path.as_deref().and_then(|path|path.parent()).unwrap_or_else(||std::path::Path::new("dist"));
    collect_css(&dom.document,&mut css,base_dir);
    let rules=css_rules(&css);
    println!("[CSS] {} regles detectees",rules.len());
    let mut root=Style::default();root.size=16;
    node_to_block(&dom.document,&rules,&root,base_dir).unwrap_or(Block{text:"Aucun contenu HTML".into(),style:root,children:vec![],image:None})
}
