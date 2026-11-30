use crate::demo::DATASETS;
use std::{fs, path::Path};

#[derive(Clone, Debug)]
pub struct Memory {
    pub id: u64,
    pub kind: String,
    pub title: String,
    pub content: String,
    pub tags: String,
    pub importance: String,
}
#[derive(Clone, Debug)]
pub struct Workflow {
    pub id: u64,
    pub name: String,
    pub description: String,
    pub trigger: String,
    pub steps: Vec<String>,
    pub status: String,
    pub last_run: String,
}
#[derive(Clone, Debug)]
pub struct Upload {
    pub id: u64,
    pub name: String,
    pub content: String,
}
#[derive(Clone, Debug)]
pub struct Event {
    pub title: String,
    pub detail: String,
}
#[derive(Clone, Debug)]
pub struct State {
    pub memory: Vec<Memory>,
    pub workflows: Vec<Workflow>,
    pub uploads: Vec<Upload>,
    pub events: Vec<Event>,
    pub connected: bool,
    pub next_id: u64,
}

impl Default for State {
    fn default() -> Self {
        let memory = [
   ("company","ESP4328","Fictional manufacturing and import-export company based in Tunis, Tunisia. Currency: TND.","company, profile"),
   ("person","Sara Ben Salah","Owner of ESP4328. Sara manages the company.","people, leadership"),
   ("person","Ahmed","Operations manager. Manages operations and deliveries.","people, operations"),
   ("person","Mariem","Accountant. Manages payroll and accounting.","people, finance"),
   ("person","Youssef","Warehouse manager. Manages inventory.","people, inventory"),
   ("person","Nour","Customer-support agent. Handles customer support.","people, support"),
   ("event","Monthly payroll deadline","Payroll is due on the 15th of each month.","payroll, deadline"),
   ("event","Supplier meeting","Supplier meeting on December 10, 2026.","supplier, date"),
   ("event","Major delivery deadline","Major delivery deadline on December 20, 2026.","delivery, date"),
   ("note","Salary confidentiality","Salary files are confidential.","payroll, security"),
   ("note","COD confirmation","COD orders must be confirmed before shipping.","delivery, COD"),
   ("preference","Monthly reports","Monthly reports must be written in French.","reports, language"),
   ("preference","Email approval","Do not send emails without approval.","email, approval"),
   ("preference","Response language","Always answer in French unless the user writes in Arabic.","language"),
   ("preference","Reliable answers","Never invent policies, prices, names, dates, or IDs. Always show sources.","sources, trust"),
   ("relationship","Company relationships","Sara manages ESP4328; Mariem manages finance; Ahmed operations; Youssef inventory; Nour customer support.","people, company"),
  ].iter().enumerate().map(|(i,(kind,title,content,tags))| Memory{id:i as u64+1,kind:kind.to_string(),title:title.to_string(),content:content.to_string(),tags:tags.to_string(),importance:if i<3{"high"}else{"medium"}.into()}).collect();
        let workflows = [
   ("Monthly salary summary","Summarize monthly salary costs by department.","data.search_sources,data.read_excel,data.calculate,report.create_markdown,human.approve,email.draft"),
   ("Unpaid invoice follow-up","Find outstanding supplier invoices and prepare a follow-up.","data.search_sources,data.read_excel,report.create_markdown,email.draft"),
   ("COD delivery follow-up","Review pending cash-on-delivery orders.","data.search_sources,data.read_excel,report.create_markdown"),
   ("Inventory low-stock report","Identify products below their reorder level.","data.read_excel,data.calculate,report.create_markdown"),
   ("Customer refund policy answer","Find and summarize the customer refund policy.","data.search_sources,data.read_document,report.create_markdown"),
  ].iter().enumerate().map(|(i,(name,description,steps))|Workflow{id:i as u64+20,name:name.to_string(),description:description.to_string(),trigger:"Manual".into(),steps:steps.split(',').map(str::to_owned).collect(),status:"Active".into(),last_run:"Never".into()}).collect();
        Self {
            memory,
            workflows,
            uploads: vec![],
            events: vec![],
            connected: false,
            next_id: 100,
        }
    }
}
fn hex(s: &str) -> String {
    s.as_bytes().iter().map(|b| format!("{b:02x}")).collect()
}
fn unhex(s: &str) -> Option<String> {
    if s.len() % 2 != 0 || !s.is_ascii() {
        return None;
    }
    let bytes = (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&s[i..i + 2], 16))
        .collect::<Result<Vec<_>, _>>()
        .ok()?;
    String::from_utf8(bytes).ok()
}
fn fields(line: &str) -> Option<Vec<String>> {
    line.split('\t').map(unhex).collect()
}
fn line(parts: &[&str]) -> String {
    parts.iter().map(|p| hex(p)).collect::<Vec<_>>().join("\t") + "\n"
}
impl State {
    pub fn load(path: &Path) -> Self {
        let Ok(data) = fs::read_to_string(path) else {
            return Self::default();
        };
        if !data.starts_with("STACKPOWER1\n") {
            return Self::default();
        }
        let mut state = Self {
            memory: vec![],
            workflows: vec![],
            uploads: vec![],
            events: vec![],
            connected: false,
            next_id: 100,
        };
        for row in data.lines().skip(1) {
            let Some(f) = fields(row) else { continue };
            match f.first().map(String::as_str) {
                Some("M") if f.len() == 7 => {
                    if let Ok(id) = f[1].parse() {
                        state.memory.push(Memory {
                            id,
                            kind: f[2].clone(),
                            title: f[3].clone(),
                            content: f[4].clone(),
                            tags: f[5].clone(),
                            importance: f[6].clone(),
                        })
                    }
                }
                Some("W") if f.len() == 8 => {
                    if let Ok(id) = f[1].parse() {
                        state.workflows.push(Workflow {
                            id,
                            name: f[2].clone(),
                            description: f[3].clone(),
                            trigger: f[4].clone(),
                            steps: f[5].split('|').map(str::to_owned).collect(),
                            status: f[6].clone(),
                            last_run: f[7].clone(),
                        })
                    }
                }
                Some("U") if f.len() == 4 => {
                    if let Ok(id) = f[1].parse() {
                        state.uploads.push(Upload {
                            id,
                            name: f[2].clone(),
                            content: f[3].clone(),
                        })
                    }
                }
                Some("E") if f.len() == 3 => state.events.push(Event {
                    title: f[1].clone(),
                    detail: f[2].clone(),
                }),
                Some("C") if f.len() == 2 => state.connected = f[1] == "true",
                Some("N") if f.len() == 2 => state.next_id = f[1].parse().unwrap_or(100),
                _ => {}
            }
        }
        state
    }
    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        let mut text = String::from("STACKPOWER1\n");
        for m in &self.memory {
            text += &line(&[
                "M",
                &m.id.to_string(),
                &m.kind,
                &m.title,
                &m.content,
                &m.tags,
                &m.importance,
            ]);
        }
        for w in &self.workflows {
            text += &line(&[
                "W",
                &w.id.to_string(),
                &w.name,
                &w.description,
                &w.trigger,
                &w.steps.join("|"),
                &w.status,
                &w.last_run,
            ]);
        }
        for u in &self.uploads {
            text += &line(&["U", &u.id.to_string(), &u.name, &u.content]);
        }
        for e in &self.events {
            text += &line(&["E", &e.title, &e.detail]);
        }
        text += &line(&["C", &self.connected.to_string()]);
        text += &line(&["N", &self.next_id.to_string()]);
        if let Some(p) = path.parent() {
            fs::create_dir_all(p)?;
        }
        let tmp = path.with_extension("tmp");
        fs::write(&tmp, text)?;
        fs::rename(tmp, path)
    }
    pub fn id(&mut self) -> u64 {
        let id = self.next_id;
        self.next_id += 1;
        id
    }
    pub fn event(&mut self, title: &str, detail: &str) {
        self.events.insert(
            0,
            Event {
                title: title.into(),
                detail: detail.into(),
            },
        );
        self.events.truncate(100);
    }
}

pub const DOCS: [(&str,&str,&str);3]=[
 ("company_profile.md","Company","ESP4328 is a fictional Tunisian manufacturing and import-export company based in Tunis. Owner: Sara Ben Salah. Currency: TND. Languages: Arabic, French and English."),
 ("refund_policy.md","Policy","Damaged products may be reported within 7 days of delivery with proof of purchase and a photo. Customer support reviews each request before approval."),
 ("delivery_zones.md","Delivery","ESP4328 delivers to Tunis, Sfax, Sousse and Nabeul. COD orders must be confirmed before shipping."),
];
pub fn category(name: &str) -> &'static str {
    match name {
        "employees.xlsx" => "People",
        "employees_salary_history.xlsx" | "monthly_payroll_november_2026.xlsx" => "Payroll",
        "customers.xlsx" => "Customers",
        "sales_orders_2026.xlsx" => "Sales",
        "inventory_products.xlsx" => "Inventory",
        "supplier_invoices.xlsx" => "Invoices",
        "delivery_tracking_cod.xlsx" => "Delivery",
        "supplier_contracts.xlsx" => "Contracts",
        "company_policies.xlsx" => "Policy",
        _ => "Other",
    }
}
pub fn dataset(name: &str) -> Option<&'static crate::demo::Dataset> {
    DATASETS.iter().find(|d| d.name == name)
}
fn value<'a>(d: &crate::demo::Dataset, row: &'a [&str], col: &str) -> &'a str {
    d.columns
        .iter()
        .position(|c| *c == col)
        .and_then(|i| row.get(i).copied())
        .unwrap_or("")
}
#[derive(Debug)]
pub struct Answer {
    pub text: String,
    pub sources: Vec<&'static str>,
    pub tools: Vec<&'static str>,
}
pub fn answer(question: &str) -> Answer {
    let q = question.to_lowercase();
    let mut a=Answer{text:"Je ne trouve pas de réponse fiable dans les données de démonstration. Essayez une question sur la paie, les factures, les livraisons, les stocks, les contrats ou les politiques.".into(),sources:vec![],tools:vec!["memory.search","data.search_sources"]};
    if ["salary", "salaries", "salaire", "paie", "payroll"]
        .iter()
        .any(|w| q.contains(w))
    {
        let d = dataset("monthly_payroll_november_2026.xlsx").expect("built-in sample exists");
        let total: i64 = d
            .rows
            .iter()
            .map(|r| value(d, r, "gross_salary_tnd").parse::<i64>().unwrap_or(0))
            .sum();
        a.text=format!("La masse salariale brute de novembre 2026 est de {total} TND pour {} employés. Calcul : somme de la colonne gross_salary_tnd.",d.rows.len());
        a.sources.push(d.name);
        a.tools.extend(["data.read_excel", "data.calculate"]);
    } else if ["refund", "rembours", "damaged", "endommag"]
        .iter()
        .any(|w| q.contains(w))
    {
        a.text = DOCS[1].2.into();
        a.sources.push(DOCS[1].0);
        a.tools.push("data.read_document");
    } else if ["stock", "inventor"].iter().any(|w| q.contains(w)) {
        let d = dataset("inventory_products.xlsx").expect("built-in sample exists");
        let rows: Vec<_> = d
            .rows
            .iter()
            .filter(|r| {
                value(d, r, "stock").parse::<i32>().unwrap_or(0)
                    < value(d, r, "reorder_level").parse::<i32>().unwrap_or(0)
            })
            .collect();
        a.text = format!(
            "{} produits sont sous le seuil de réapprovisionnement : {}.",
            rows.len(),
            rows.iter()
                .map(|r| format!(
                    "{} ({}/{})",
                    value(d, r, "product"),
                    value(d, r, "stock"),
                    value(d, r, "reorder_level")
                ))
                .collect::<Vec<_>>()
                .join(", ")
        );
        a.sources.push(d.name);
        a.tools.extend(["data.read_excel", "data.calculate"]);
    } else if ["cod", "deliver", "livraison"]
        .iter()
        .any(|w| q.contains(w))
    {
        let d = dataset("delivery_tracking_cod.xlsx").expect("built-in sample exists");
        let rows: Vec<_> = d
            .rows
            .iter()
            .filter(|r| value(d, r, "status") == "pending")
            .collect();
        a.text=format!("{} livraisons COD sont en attente : {}. Les commandes COD doivent être confirmées avant expédition.",rows.len(),rows.iter().map(|r|format!("{} ({})",value(d,r,"delivery_id"),value(d,r,"order_id"))).collect::<Vec<_>>().join(", "));
        a.sources.push(d.name);
        a.tools.push("data.read_excel");
    } else if ["supplier", "fournisseur"].iter().any(|w| q.contains(w))
        && ["invoice", "facture", "impay", "unpaid"]
            .iter()
            .any(|w| q.contains(w))
    {
        let d = dataset("supplier_invoices.xlsx").expect("built-in sample exists");
        let rows: Vec<_> = d
            .rows
            .iter()
            .filter(|r| value(d, r, "status") == "unpaid")
            .collect();
        a.text = format!(
            "{} factures fournisseurs impayées : {}.",
            rows.len(),
            rows.iter()
                .map(|r| format!(
                    "{} — {} ({} TND)",
                    value(d, r, "invoice_id"),
                    value(d, r, "supplier"),
                    value(d, r, "amount_tnd")
                ))
                .collect::<Vec<_>>()
                .join("; ")
        );
        a.sources.push(d.name);
        a.tools.push("data.read_excel");
    } else if ["invoice", "facture", "impay", "unpaid"]
        .iter()
        .any(|w| q.contains(w))
    {
        let d = dataset("sales_orders_2026.xlsx").expect("built-in sample exists");
        let customers = dataset("customers.xlsx").expect("built-in sample exists");
        let rows: Vec<_> = d
            .rows
            .iter()
            .filter(|r| value(d, r, "payment_status") == "unpaid")
            .collect();
        a.text=format!("{} commandes clients sont impayées : {}. Ces données concernent des commandes, pas des factures clients.",rows.len(),rows.iter().map(|r|{let id=value(d,r,"customer_id");let customer=customers.rows.iter().find(|c|value(customers,c,"customer_id")==id).map(|c|value(customers,c,"name")).unwrap_or(id);format!("{} — {} ({} TND)",value(d,r,"order_id"),customer,value(d,r,"total_tnd"))}).collect::<Vec<_>>().join("; "));
        a.sources.extend([d.name, customers.name]);
        a.tools.push("data.read_excel");
    } else if ["contract", "contrat"].iter().any(|w| q.contains(w)) {
        let d = dataset("supplier_contracts.xlsx").expect("built-in sample exists");
        a.text=format!("Dates d'expiration des contrats : {}. Vérifiez les dates par rapport à la date actuelle.",d.rows.iter().map(|r|format!("{} : {}",value(d,r,"supplier"),value(d,r,"expiry_date"))).collect::<Vec<_>>().join("; "));
        a.sources.push(d.name);
        a.tools.push("data.read_excel");
    } else if ["company", "profile", "entreprise", "esp4328"]
        .iter()
        .any(|w| q.contains(w))
    {
        a.text = DOCS[0].2.into();
        a.sources.push(DOCS[0].0);
        a.tools.push("data.read_document");
    }
    a
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn payroll_is_calculated_from_seed() {
        let a = answer("salary expense");
        assert!(a.text.contains("38250 TND"));
        assert_eq!(a.sources, vec!["monthly_payroll_november_2026.xlsx"]);
    }
    #[test]
    fn state_round_trips_and_empty_does_not_reseed() {
        let path = std::env::temp_dir().join(format!("stackpower-test-{}", std::process::id()));
        let mut s = State::default();
        s.memory.clear();
        s.event("Test", "hello\n world");
        s.save(&path).unwrap();
        let restored = State::load(&path);
        assert!(restored.memory.is_empty());
        assert_eq!(restored.events[0].detail, "hello\n world");
        let _ = fs::remove_file(path);
    }
    #[test]
    fn unknown_questions_are_not_invented() {
        assert!(answer("something unknown").text.contains("ne trouve pas"));
    }
}
