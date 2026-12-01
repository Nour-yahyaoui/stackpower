//! A small, read-only demo query layer. User input never becomes SQL.
//! SQLite's C API is wrapped here so the Rust web demo needs no Cargo crates.
use std::{
    ffi::{c_char, c_int, c_void, CStr, CString},
    fs,
    path::{Path, PathBuf},
    ptr,
};

#[repr(C)]
struct Sqlite {
    _private: [u8; 0],
}
#[repr(C)]
struct Statement {
    _private: [u8; 0],
}
#[cfg_attr(
    target_os = "linux",
    link(name = "libsqlite3.so.0", kind = "dylib", modifiers = "+verbatim")
)]
#[cfg_attr(not(target_os = "linux"), link(name = "sqlite3"))]
extern "C" {
    fn sqlite3_open_v2(
        name: *const c_char,
        db: *mut *mut Sqlite,
        flags: c_int,
        vfs: *const c_char,
    ) -> c_int;
    fn sqlite3_close(db: *mut Sqlite) -> c_int;
    fn sqlite3_errmsg(db: *mut Sqlite) -> *const c_char;
    fn sqlite3_exec(
        db: *mut Sqlite,
        sql: *const c_char,
        callback: Option<
            unsafe extern "C" fn(*mut c_void, c_int, *mut *mut c_char, *mut *mut c_char) -> c_int,
        >,
        arg: *mut c_void,
        err: *mut *mut c_char,
    ) -> c_int;
    fn sqlite3_prepare_v2(
        db: *mut Sqlite,
        sql: *const c_char,
        len: c_int,
        stmt: *mut *mut Statement,
        tail: *mut *const c_char,
    ) -> c_int;
    fn sqlite3_step(stmt: *mut Statement) -> c_int;
    fn sqlite3_finalize(stmt: *mut Statement) -> c_int;
    fn sqlite3_column_count(stmt: *mut Statement) -> c_int;
    fn sqlite3_column_text(stmt: *mut Statement, column: c_int) -> *const u8;
}
const OK: c_int = 0;
const ROW: c_int = 100;
const DONE: c_int = 101;
const READONLY: c_int = 0x00000001;
const READWRITE: c_int = 0x00000002;
const CREATE: c_int = 0x00000004;

struct Connection(*mut Sqlite);
impl Connection {
    fn open(path: &Path, flags: c_int) -> Result<Self, String> {
        let path = path.to_str().ok_or("Database path is not valid UTF-8")?;
        let path = CString::new(path).map_err(|_| "Invalid database path")?;
        let mut db = ptr::null_mut();
        // SQLite initializes the handle even when opening fails; it must then be closed.
        let status = unsafe { sqlite3_open_v2(path.as_ptr(), &mut db, flags, ptr::null()) };
        if status != OK {
            let message = if db.is_null() {
                "Could not open SQLite database".into()
            } else {
                unsafe {
                    CStr::from_ptr(sqlite3_errmsg(db))
                        .to_string_lossy()
                        .into_owned()
                }
            };
            if !db.is_null() {
                unsafe {
                    sqlite3_close(db);
                }
            }
            return Err(message);
        }
        Ok(Self(db))
    }
    fn error(&self) -> String {
        unsafe {
            CStr::from_ptr(sqlite3_errmsg(self.0))
                .to_string_lossy()
                .into_owned()
        }
    }
    fn exec(&self, sql: &'static str) -> Result<(), String> {
        let sql = CString::new(sql).map_err(|_| "Invalid SQL")?;
        let status =
            unsafe { sqlite3_exec(self.0, sql.as_ptr(), None, ptr::null_mut(), ptr::null_mut()) };
        if status == OK {
            Ok(())
        } else {
            Err(self.error())
        }
    }
    fn query(&self, sql: &'static str) -> Result<Vec<Vec<String>>, String> {
        let sql = CString::new(sql).map_err(|_| "Invalid SQL")?;
        let mut raw = ptr::null_mut();
        if unsafe { sqlite3_prepare_v2(self.0, sql.as_ptr(), -1, &mut raw, ptr::null_mut()) } != OK
        {
            return Err(self.error());
        }
        struct Guard(*mut Statement);
        impl Drop for Guard {
            fn drop(&mut self) {
                unsafe {
                    sqlite3_finalize(self.0);
                }
            }
        }
        let stmt = Guard(raw);
        let mut rows = Vec::new();
        loop {
            match unsafe { sqlite3_step(stmt.0) } {
                ROW => {
                    let count = unsafe { sqlite3_column_count(stmt.0) };
                    let mut row = Vec::new();
                    for index in 0..count {
                        let value = unsafe { sqlite3_column_text(stmt.0, index) };
                        row.push(if value.is_null() {
                            String::new()
                        } else {
                            unsafe { CStr::from_ptr(value.cast()).to_string_lossy().into_owned() }
                        });
                    }
                    rows.push(row);
                }
                DONE => break,
                _ => return Err(self.error()),
            }
        }
        Ok(rows)
    }
}
impl Drop for Connection {
    fn drop(&mut self) {
        unsafe {
            sqlite3_close(self.0);
        }
    }
}

const INIT: &str = "BEGIN IMMEDIATE;
CREATE TABLE customers (id TEXT PRIMARY KEY, name TEXT NOT NULL, city TEXT NOT NULL);
CREATE TABLE products (id TEXT PRIMARY KEY, name TEXT NOT NULL, unit_price_millimes INTEGER NOT NULL CHECK(unit_price_millimes >= 0), stock INTEGER NOT NULL CHECK(stock >= 0), reorder_level INTEGER NOT NULL CHECK(reorder_level >= 0));
CREATE TABLE orders (id TEXT PRIMARY KEY, customer_id TEXT NOT NULL REFERENCES customers(id), product_id TEXT NOT NULL REFERENCES products(id), quantity INTEGER NOT NULL CHECK(quantity > 0), total_millimes INTEGER NOT NULL CHECK(total_millimes >= 0), payment_status TEXT NOT NULL CHECK(payment_status IN ('paid','unpaid')), order_date TEXT NOT NULL);
INSERT INTO customers VALUES ('C001','Amine Trabelsi','Tunis'),('C002','Ines Mansouri','Sfax'),('C003','Sami Gharbi','Sousse'),('C004','Rim Bouzid','Nabeul');
INSERT INTO products VALUES ('P001','Industrial filter',45000,5,10),('P002','Safety gloves',12500,24,12),('P003','Steel valve',78000,4,8),('P004','Packing tape',6500,40,15);
INSERT INTO orders VALUES ('O001','C001','P001',2,90000,'paid','2026-11-01'),('O002','C002','P002',4,50000,'unpaid','2026-11-03'),('O003','C003','P003',1,78000,'paid','2026-11-05'),('O004','C001','P004',10,65000,'unpaid','2026-11-08'),('O005','C004','P001',1,45000,'paid','2026-11-10'),('O006','C003','P002',2,25000,'unpaid','2026-11-12');
PRAGMA user_version = 1;
COMMIT;";
const CUSTOMERS: &str = "SELECT id, name, city FROM customers ORDER BY id LIMIT 100";
const PRODUCTS: &str = "SELECT id, name, unit_price_millimes, stock, reorder_level FROM products ORDER BY id LIMIT 100";
const ORDERS: &str = "SELECT o.id, c.name, p.name, o.quantity, o.total_millimes, o.payment_status, o.order_date FROM orders o JOIN customers c ON c.id=o.customer_id JOIN products p ON p.id=o.product_id ORDER BY o.id LIMIT 100";
const UNPAID: &str = "SELECT o.id, c.name, p.name, o.total_millimes FROM orders o JOIN customers c ON c.id=o.customer_id JOIN products p ON p.id=o.product_id WHERE o.payment_status='unpaid' ORDER BY o.id LIMIT 100";
const TOTAL: &str = "SELECT COUNT(*), COALESCE(SUM(total_millimes),0) FROM orders";
const LOW: &str = "SELECT id, name, stock, reorder_level FROM products WHERE stock < reorder_level ORDER BY id LIMIT 100";

#[derive(Clone)]
pub struct Database {
    path: PathBuf,
}
pub struct Table {
    pub id: &'static str,
    pub title: &'static str,
    pub columns: &'static [&'static str],
    pub rows: Vec<Vec<String>>,
}
pub struct DbAnswer {
    pub text: String,
    pub tables: Vec<&'static str>,
    pub query_description: &'static str,
}
impl Database {
    pub fn initialize(path: PathBuf) -> Result<Self, String> {
        if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let conn = Connection::open(&path, READWRITE | CREATE)?;
        conn.exec("PRAGMA foreign_keys = ON;")?;
        let version = conn
            .query("PRAGMA user_version")?
            .first()
            .and_then(|row| row.first())
            .cloned()
            .unwrap_or_default();
        match version.as_str() {
            "0" => {
                let existing = conn.query("SELECT name FROM sqlite_master WHERE type IN ('table','view') AND name NOT LIKE 'sqlite_%' LIMIT 1")?;
                if !existing.is_empty() {
                    return Err("Refusing to seed an existing, unrecognized database".into());
                }
                conn.exec(INIT)?;
            }
            "1" => {}
            _ => return Err("Unsupported demo database version".into()),
        }
        // Surface a mismatched or damaged database immediately instead of returning invented answers.
        conn.query(CUSTOMERS)?;
        conn.query(PRODUCTS)?;
        conn.query(ORDERS)?;
        drop(conn);
        Ok(Self { path })
    }
    fn read(&self, sql: &'static str) -> Result<Vec<Vec<String>>, String> {
        Connection::open(&self.path, READONLY)?.query(sql)
    }
    pub fn tables(&self) -> Result<Vec<Table>, String> {
        Ok(vec![
            Table {
                id: "customers",
                title: "Customers",
                columns: &["ID", "Name", "City"],
                rows: self.read(CUSTOMERS)?,
            },
            Table {
                id: "products",
                title: "Products",
                columns: &[
                    "ID",
                    "Name",
                    "Unit price (millimes)",
                    "Stock",
                    "Reorder level",
                ],
                rows: self.read(PRODUCTS)?,
            },
            Table {
                id: "orders",
                title: "Orders",
                columns: &[
                    "ID",
                    "Customer",
                    "Product",
                    "Quantity",
                    "Total (millimes)",
                    "Payment",
                    "Date",
                ],
                rows: self.read(ORDERS)?,
            },
        ])
    }
    // Explicitly require a database keyword so existing example-file questions keep their meaning.
    pub fn answer(&self, question: &str) -> Option<Result<DbAnswer, String>> {
        if !is_database_question(question) {
            return None;
        }
        let q = question.to_lowercase();
        let asks_sql = has_word(&q, "sql");
        let products = ["product", "produit"].iter().any(|w| q.contains(w));
        let result = if has_word(&q, "mysql") || has_word(&q, "mariadb") || has_word(&q, "xampp") {
            Ok(DbAnswer { text: "The MySQL / MariaDB connection currently exposes allowlisted schema metadata only; Agent Chat cannot read its rows or know your table names. Open MySQL under More to inspect the configured schema.".into(), tables: vec![], query_description: "No database query was run" })
        } else if asks_sql && products && ["all", "tous", "toutes"].iter().any(|w| has_word(&q, w))
        {
            Ok(DbAnswer { text: "For StackPower's built-in sample SQLite database, the products table can be read with:\n\nSELECT * FROM products;\n\nThis is an example, not an executed query. Your own database may use a different table name; StackPower has not inspected its data.".into(), tables: vec![], query_description: "SQL example only; no query was run" })
        } else if asks_sql {
            Ok(DbAnswer { text: "Agent Chat cannot generate or execute arbitrary SQL against your database. You can browse the sample SQLite tables and use its predefined read-only questions; the optional MySQL integration only inspects schema metadata.".into(), tables: vec![], query_description: "No database query was run" })
        } else if ["unpaid", "impay", "non pay"].iter().any(|w| q.contains(w)) {
            self.read(UNPAID).map(|rows| DbAnswer {
                text: if rows.is_empty() {
                    "Aucune commande impayée dans la base SQLite.".into()
                } else {
                    format!(
                        "{} commande(s) impayée(s) affichée(s) (maximum 100) : {}.",
                        rows.len(),
                        rows.iter()
                            .map(|r| format!("{} — {} — {} : {} TND", r[0], r[1], r[2], tnd(&r[3])))
                            .collect::<Vec<_>>()
                            .join(" ; ")
                    )
                },
                tables: vec!["orders", "customers", "products"],
                query_description:
                    "Read unpaid orders joined to customers and products (read-only SQL)",
            })
        } else if ["total", "revenue", "chiffre", "ventes"]
            .iter()
            .any(|w| q.contains(w))
        {
            self.read(TOTAL).and_then(|rows|rows.first().cloned().ok_or("Missing aggregate result".into())).map(|r|DbAnswer{text:format!("Total des {} commandes dans la base SQLite : {} TND (toutes les commandes, payées et impayées).",r[0],tnd(&r[1])),tables:vec!["orders"],query_description:"Count orders and sum their stored totals (read-only SQL)"})
        } else if ["stock", "inventory", "inventaire"]
            .iter()
            .any(|w| q.contains(w))
        {
            self.read(LOW).map(|rows| DbAnswer {
                text: if rows.is_empty() {
                    "Aucun produit sous le seuil de stock dans la base SQLite.".into()
                } else {
                    format!(
                        "{} produit(s) affiché(s) sous le seuil de stock (maximum 100) : {}.",
                        rows.len(),
                        rows.iter()
                            .map(|r| format!("{} : {} (seuil {})", r[1], r[2], r[3]))
                            .collect::<Vec<_>>()
                            .join(" ; ")
                    )
                },
                tables: vec!["products"],
                query_description: "Find products below their reorder level (read-only SQL)",
            })
        } else if products {
            self.read(PRODUCTS).map(|rows| DbAnswer {
                text: if rows.is_empty() {
                    "No products in the sample SQLite database.".into()
                } else {
                    format!(
                        "{} product(s) from the sample SQLite database (up to 100): {}.",
                        rows.len(),
                        rows.iter()
                            .map(|r| format!(
                                "{} — {}: stock {}, reorder level {}",
                                r[0], r[1], r[3], r[4]
                            ))
                            .collect::<Vec<_>>()
                            .join(" ; ")
                    )
                },
                tables: vec!["products"],
                query_description: "List products from the sample SQLite database (read-only SQL)",
            })
        } else if ["customer", "client"].iter().any(|w| q.contains(w)) {
            self.read(CUSTOMERS).map(|rows| DbAnswer {
                text: if rows.is_empty() {
                    "Aucun client dans la base SQLite.".into()
                } else {
                    format!(
                        "{} client(s) affiché(s) dans la base SQLite (maximum 100) : {}.",
                        rows.len(),
                        rows.iter()
                            .map(|r| format!("{} — {} ({})", r[0], r[1], r[2]))
                            .collect::<Vec<_>>()
                            .join(" ; ")
                    )
                },
                tables: vec!["customers"],
                query_description: "List customers (read-only SQL)",
            })
        } else if ["order", "commande"].iter().any(|w| q.contains(w)) {
            self.read(ORDERS).map(|rows| DbAnswer {
                text: if rows.is_empty() {
                    "Aucune commande dans la base SQLite.".into()
                } else {
                    format!(
                        "{} commande(s) affichée(s) dans la base SQLite (maximum 100) : {}.",
                        rows.len(),
                        rows.iter()
                            .map(|r| format!(
                                "{} — {} — {} : {} TND ({})",
                                r[0],
                                r[1],
                                r[2],
                                tnd(&r[4]),
                                r[5]
                            ))
                            .collect::<Vec<_>>()
                            .join(" ; ")
                    )
                },
                tables: vec!["orders", "customers", "products"],
                query_description: "List orders joined to customers and products (read-only SQL)",
            })
        } else {
            Ok(DbAnswer{text:"Je peux interroger la base SQLite sur les clients, les commandes, les commandes impayées, le total des commandes ou les produits en stock bas. Essayez par exemple « database unpaid orders ».".into(),tables:vec![],query_description:"No database query was run"})
        };
        Some(result)
    }
}
fn has_word(text: &str, word: &str) -> bool {
    text.split(|c: char| !c.is_alphanumeric() && c != '_')
        .any(|part| part == word)
}
pub fn is_database_question(question: &str) -> bool {
    let q = question.to_lowercase();
    [
        "database",
        "sqlite",
        "base de données",
        "base de donnees",
        "bdd",
    ]
    .iter()
    .any(|word| q.contains(word))
        || has_word(&q, "db")
        || ((has_word(&q, "sql") || has_word(&q, "mysql") || has_word(&q, "mariadb"))
            && (q.contains("product") || q.contains("produit")))
}
fn tnd(millimes: &str) -> String {
    match millimes.parse::<i64>() {
        Ok(value) => format!("{}.{:03}", value / 1000, value % 1000),
        Err(_) => "indisponible".into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn path(label: &str) -> PathBuf {
        std::env::temp_dir().join(format!(
            "stackpower-db-{label}-{}-{:?}.db",
            std::process::id(),
            std::thread::current().id()
        ))
    }
    #[test]
    fn seed_is_relational_and_idempotent() {
        let path = path("seed");
        let db = Database::initialize(path.clone()).unwrap();
        let tables = db.tables().unwrap();
        assert_eq!(
            tables.iter().map(|t| t.rows.len()).collect::<Vec<_>>(),
            vec![4, 4, 6]
        );
        let c = Connection::open(&path, READWRITE).unwrap();
        c.exec("PRAGMA foreign_keys=ON").unwrap();
        assert!(c
            .exec("INSERT INTO orders VALUES ('BAD','missing','P001',1,1000,'paid','2026-01-01')")
            .is_err());
        c.exec("UPDATE products SET stock=1 WHERE id='P002'")
            .unwrap();
        drop(c);
        let reopened = Database::initialize(path.clone()).unwrap();
        assert_eq!(reopened.tables().unwrap()[1].rows[1][3], "1");
        assert!(reopened
            .answer("database low stock")
            .unwrap()
            .unwrap()
            .text
            .contains("Safety gloves"));
        fs::remove_file(path).unwrap();
    }
    #[test]
    fn predefined_queries_use_live_data_and_report_sources() {
        let path = path("query");
        let db = Database::initialize(path.clone()).unwrap();
        let a = db.answer("database unpaid orders").unwrap().unwrap();
        assert!(a.text.contains("3 commande(s)"));
        assert!(a.text.contains("Ines Mansouri"));
        assert_eq!(a.tables, vec!["orders", "customers", "products"]);
        assert!(db
            .answer("database total sales")
            .unwrap()
            .unwrap()
            .text
            .contains("353.000 TND"));
        assert!(db.answer("salary").is_none());
        assert!(Connection::open(&path, READONLY)
            .unwrap()
            .exec("DELETE FROM orders")
            .is_err());
        let _ = db
            .answer("database orders; DROP TABLE orders")
            .unwrap()
            .unwrap();
        assert_eq!(db.tables().unwrap()[2].rows.len(), 6);
        Connection::open(&path, READWRITE)
            .unwrap()
            .exec("UPDATE orders SET payment_status='paid' WHERE id='O002'")
            .unwrap();
        assert!(db
            .answer("database unpaid orders")
            .unwrap()
            .unwrap()
            .text
            .contains("2 commande(s)"));
        fs::remove_file(&path).unwrap();
        assert!(db.answer("database unpaid orders").unwrap().is_err());
    }
    #[test]
    fn db_abbreviation_and_product_sql_example_are_safe() {
        let path = path("product_example");
        let db = Database::initialize(path.clone()).unwrap();
        let example = db
            .answer("which sql code to run to get all products in the db")
            .unwrap()
            .unwrap();
        assert!(example.text.contains("SELECT * FROM products;"));
        assert!(example.text.contains("not an executed query"));
        assert!(example.tables.is_empty());
        let list = db.answer("show products in the db").unwrap().unwrap();
        assert!(list.text.contains("Industrial filter"));
        assert_eq!(list.tables, vec!["products"]);
        let mysql = db
            .answer("mysql database show all products")
            .unwrap()
            .unwrap();
        assert!(mysql.text.contains("cannot read its rows"));
        assert!(mysql.tables.is_empty());
        assert!(!is_database_question("help debug my app"));
        assert!(!is_database_question("what does adblock mean"));
        fs::remove_file(path).unwrap();
    }
    #[test]
    fn refuses_unrecognized_existing_database() {
        let path = path("unknown");
        Connection::open(&path, READWRITE | CREATE)
            .unwrap()
            .exec("CREATE TABLE precious (value TEXT)")
            .unwrap();
        assert!(Database::initialize(path.clone()).is_err());
        fs::remove_file(path).unwrap();
    }
}
