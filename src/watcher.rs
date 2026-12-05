fn files_used_by_page()->Vec<PathBuf> {
    let mut files=Vec::new();
    let Some(html_path)=find_html_file() else { return files; };
    files.push(html_path.clone());
    let Ok(source)=fs::read_to_string(&html_path) else { return files; };
    let dom=parse_document(RcDom::default(),Default::default()).one(source);
    let base_dir=html_path.parent().unwrap_or_else(||Path::new("dist"));
    fn collect(node:&Handle,base_dir:&Path,files:&mut Vec<PathBuf>) {
        if let NodeData::Element{name,..}=&node.data {
            let mut resource=String::new();
            if name.local.as_ref()=="link" {
                let rel=attr(node,"rel");
                if rel.split_whitespace().any(|part|part.eq_ignore_ascii_case("stylesheet")) { resource=attr(node,"href"); }
            } else if name.local.as_ref()=="img" { resource=attr(node,"src"); }
            if !resource.is_empty() {
                let candidate=PathBuf::from(&resource);
                let resolved=if candidate.is_absolute(){candidate}else{base_dir.join(candidate)};
                if let Ok(path)=fs::canonicalize(&resolved) {
                    if path.is_file() && !files.contains(&path) { files.push(path); }
                }
            }
        }
        for child in node.children.borrow().iter() { collect(child,base_dir,files); }
    }
    collect(&dom.document,base_dir,&mut files);
    files
}

fn start_file_watcher() {
    let files=files_used_by_page();
    if files.is_empty() {
        println!("[WATCHER] Aucun fichier HTML/CSS a surveiller");
        return;
    }
    let watched_files:std::collections::HashSet<PathBuf>=files.iter().filter_map(|path|fs::canonicalize(path).ok()).collect();
    let mut directories=Vec::new();
    for file in &watched_files {
        if let Some(parent)=file.parent() {
            if !directories.iter().any(|directory:&PathBuf|directory==parent) {
                directories.push(parent.to_path_buf());
            }
        }
    }
    println!("[WATCHER] Surveillance de {} ressource(s) HTML/CSS/image(s)",watched_files.len());
    for file in &watched_files { println!("[WATCHER] {}",file.display()); }

    thread::spawn(move || {
        use notify::{Event, RecommendedWatcher, RecursiveMode, Watcher};
        use std::sync::mpsc;
        let (sender,receiver)=mpsc::channel::<notify::Result<Event>>();
        let mut watcher:RecommendedWatcher=match notify::recommended_watcher(move |event| {
            let _=sender.send(event);
        }) {
            Ok(watcher)=>watcher,
            Err(error)=>{ eprintln!("[WATCHER][ERREUR] Creation impossible: {error}"); return; }
        };
        for directory in &directories {
            if let Err(error)=watcher.watch(directory,RecursiveMode::NonRecursive) {
                eprintln!("[WATCHER][ERREUR] Surveillance impossible pour {}: {error}",directory.display());
            }
        }
        loop {
            match receiver.recv() {
                Ok(Ok(event))=>{
                    let changed=event.paths.iter().filter_map(|path|fs::canonicalize(path).ok())
                        .any(|path|watched_files.contains(&path));
                    if changed {
                        thread::sleep(Duration::from_millis(400));
                        while receiver.try_recv().is_ok() {}
                        println!("[WATCHER] Fichier HTML/CSS modifie, redemarrage...");
                        match std::env::current_exe() {
                            Ok(executable)=>{
                                let current_dir=std::env::current_dir().ok();
                                let mut command=std::process::Command::new(executable);
                                if let Some(directory)=current_dir { command.current_dir(directory); }
                                match command.spawn() {
                                    Ok(_)=>std::process::exit(0),
                                    Err(error)=>eprintln!("[WATCHER][ERREUR] Redemarrage impossible: {error}")
                                }
                            },
                            Err(error)=>eprintln!("[WATCHER][ERREUR] Executable introuvable: {error}")
                        }
                    }
                },
                Ok(Err(error))=>eprintln!("[WATCHER][ERREUR] {error}"),
                Err(_)=>return
            }
        }
    });
}

