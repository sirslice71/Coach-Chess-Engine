use coach_engine::coach2_search::{clock::{ClockSession, clock_lead_eligible}, uci::UciSession, search::VirtualClock};
use std::io::{self, BufRead};
fn opt(x: Option<f64>) -> String { x.map_or("null".to_string(), |v| v.to_string()) }
fn main() {
    for line in io::stdin().lock().lines() {
        let line=line.unwrap(); let f: Vec<_>=line.split('\t').collect();
        assert_eq!(f.len(),5);
        let mut s=UciSession::new(16);
        for cmd in ["uci".to_string(),"setoption name OpeningVariety value false".to_string(),
            "setoption name Telemetry value true".to_string(),
            format!("setoption name ClockLeadExtension value {}",f[3]),format!("position fen {}",f[1])] {
            s.handle_line(&cmd);
        }
        let tick: f64=f[4].parse().unwrap();
        s.virtual_clock=Some(VirtualClock{base_ms:0.0,ms_per_node:tick});
        let full: f64=f[1].split_whitespace().nth(5).unwrap().parse().unwrap();
        let tokens: Vec<_>=f[2].split_whitespace().collect();
        let eligible=clock_lead_eligible(s.search().pos.white_to_move(),full,&tokens);
        let settings=*s.settings();
        let mut planner=ClockSession::new(settings);
        let plan=planner.plan(&s.search().pos,full,&tokens);
        let options=plan.search(0.0,&settings).map(|(_,o)|o);
        let output=s.handle_line(f[2]);
        let search=s.search();
        println!("{{\"id\":{:?},\"on\":{},\"eligible\":{},\"hard\":{},\"soft\":{},\"finalSoft\":{},\"elapsed\":{},\"extensions\":{},\"nodes\":{},\"lines\":{:?}}}",
            f[0],f[3],eligible,opt(options.and_then(|o|o.deadline_ms)),opt(options.and_then(|o|o.soft_deadline_ms)),
            opt(search.clock_lead_final_soft_ms),search.clock_ms(),search.clock_lead_extensions,search.stats.nodes,output);
    }
}
