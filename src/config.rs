#[derive(Clone)]
struct HotbarButton { action:String, label:String }
#[derive(Clone, Copy)]
struct PositionValue { value:f32, percent:bool }
impl PositionValue {
    fn resolve(self, total:i32)->i32 {
        if self.percent { (total as f32*self.value/100.0).round() as i32 }
        else { self.value.round() as i32 }
    }
}
#[derive(Clone)]
struct HotbarDesign {
    height:i32, background:Option<u32>, buttons:Vec<HotbarButton>,
    top:PositionValue, bottom:Option<PositionValue>, left:PositionValue, deg:f32
}
impl HotbarDesign {
    fn resolve_top(&self, total_height:i32)->i32 {
        if let Some(bottom)=self.bottom {
            total_height-self.height-bottom.resolve(total_height)
        } else if self.top.percent {
            ((total_height-self.height).max(0) as f32*self.top.value/100.0).round() as i32
        } else {
            self.top.resolve(total_height)
        }
    }
}
static HOTBAR: OnceLock<HotbarDesign> = OnceLock::new();

fn find_hotbar_file()->Option<PathBuf> {
    let path=std::env::current_dir().ok()?.join("dist").join("hotbar.design");
    path.is_file().then_some(path)
}
fn parse_position_value(source:&str)->PositionValue {
    let value=source.trim().trim_end_matches(',').trim();
    if let Some(percent)=value.strip_suffix('%') {
        PositionValue { value:percent.trim().parse().unwrap_or(0.0), percent:true }
    } else {
        PositionValue { value:value.trim_end_matches("px").trim().parse().unwrap_or(0.0), percent:false }
    }
}
fn load_hotbar_design()->HotbarDesign {
    let mut design=HotbarDesign {
        height:30, background:None, buttons:Vec::new(),
        top:PositionValue {value:0.0,percent:false}, bottom:None,
        left:PositionValue {value:0.0,percent:false},
        deg:0.0
    };
    let Some(path)=find_hotbar_file() else {
        println!("[HOTBAR] hotbar.design absent, hotbar desactivee");
        return HotbarDesign { height:0, ..design };
    };
    println!("[HOTBAR] Design charge: {}",path.display());
    let source=match fs::read_to_string(path) {
        Ok(value)=>value,
        Err(error)=>{eprintln!("[HOTBAR] Lecture impossible: {error}");return HotbarDesign {height:0,..design};}
    };
    let mut in_position=false;
    let mut in_elements=false;
    for line in source.lines() {
        let line=line.trim().trim_end_matches(',');
        if line.starts_with("position(") { in_position=true; continue; }
        if line.starts_with("addelements(") { in_elements=true; continue; }
        if in_position {
            if line.starts_with(')') { in_position=false; continue; }
            if let Some(value)=line.strip_prefix("top:") { design.top=parse_position_value(value); design.bottom=None; }
            else if let Some(value)=line.strip_prefix("bottom:") { design.bottom=Some(parse_position_value(value)); }
            else if let Some(value)=line.strip_prefix("left:") { design.left=parse_position_value(value); }
            else if let Some(value)=line.strip_prefix("deg:") { design.deg=value.trim().trim_end_matches('%').parse().unwrap_or(0.0); }
            continue;
        }
        if in_elements && line.starts_with(')') { in_elements=false; continue; }
        if let Some(value)=line.strip_prefix("height:") {
            design.height=value.trim().trim_end_matches("px").parse::<i32>().unwrap_or(30).clamp(0,1000);
        } else if let Some(value)=line.strip_prefix("background:") {
            design.background=parse_color(value);
        } else if in_elements && line.starts_with("button.") {
            if let Some((action,rest))=line[7..].split_once('(') {
                let label=rest.split(')').next().unwrap_or("").trim().to_string();
                let action=action.trim().to_lowercase();
                if matches!(action.as_str(),"close"|"min"|"max") {
                    design.buttons.push(HotbarButton { action, label });
                } else { eprintln!("[HOTBAR] Action inconnue ignoree: {action}"); }
            }
        }
    }
    println!("[HOTBAR] hauteur={}px, position top={}{} left={}{} deg={}, {} boutons",
        design.height,design.top.value,if design.top.percent{"%"}else{"px"},
        design.left.value,if design.left.percent{"%"}else{"px"},design.deg,design.buttons.len());
    design
}

#[derive(Clone, Copy)]
struct WindowConfig { width:i32, height:i32, min_width:i32, min_height:i32, max_width:i32, max_height:i32, show_title_bar:bool }
static WINDOW_CONFIG: OnceLock<WindowConfig> = OnceLock::new();

impl Default for WindowConfig {
    fn default() -> Self { Self { width:1000, height:720, min_width:400, min_height:300, max_width:0, max_height:0, show_title_bar:true } }
}
fn find_config_file()->Option<PathBuf> {
    let path=std::env::current_dir().ok()?.join("dist").join("config.json");
    path.is_file().then_some(path)
}
fn load_window_config()->WindowConfig {
    let Some(path)=find_config_file() else { println!("[CONFIG] config.json absent, valeurs par defaut"); return WindowConfig::default(); };
    println!("[CONFIG] Fichier charge: {}",path.display());
    let source=match fs::read_to_string(path) { Ok(value)=>value,Err(error)=>{eprintln!("[CONFIG] Lecture impossible: {error}");return WindowConfig::default();} };
    let json:serde_json::Value=match serde_json::from_str(&source) { Ok(value)=>value,Err(error)=>{eprintln!("[CONFIG] JSON invalide: {error}");return WindowConfig::default();} };
    let defaults=WindowConfig::default();
    let number=|key:&str,fallback:i32| json.get(key).and_then(|v|v.as_i64()).map(|v|v.clamp(0,10000) as i32).unwrap_or(fallback);
    let mut config=WindowConfig {
        width:number("width",defaults.width), height:number("height",defaults.height),
        min_width:number("min_width",defaults.min_width), min_height:number("min_height",defaults.min_height),
        max_width:number("max_width",defaults.max_width), max_height:number("max_height",defaults.max_height),
        show_title_bar:json.get("show_title_bar").and_then(|v|v.as_bool()).unwrap_or(defaults.show_title_bar),
    };
    config.min_width=config.min_width.max(100);
    config.min_height=config.min_height.max(100);
    if config.max_width>0 { config.max_width=config.max_width.max(config.min_width); }
    if config.max_height>0 { config.max_height=config.max_height.max(config.min_height); }
    config.width=config.width.clamp(config.min_width,config.max_width.max(config.min_width));
    config.height=config.height.clamp(config.min_height,config.max_height.max(config.min_height));
    println!("[CONFIG] width={} height={} min={}x{} max={}x{} title_bar={}",config.width,config.height,config.min_width,config.min_height,config.max_width,config.max_height,config.show_title_bar);
    config
}
