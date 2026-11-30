# ESP4328 demo data

All people, companies and transactions in this folder are fictional. Amounts are in TND and dates are in 2026. The Rust web demo includes equivalent sample records compiled into `web/src/demo.rs`; the files here are provided for inspection, not parsed at startup.

| File | Contents and useful columns | Demo use |
|---|---|---|
| `employees.xlsx` | `employee_id`, `name`, `department`, `role`, `monthly_salary_tnd` | People directory |
| `employees_salary_history.xlsx` | Employee IDs, names, effective dates, salary | Salary history |
| `monthly_payroll_november_2026.xlsx` | Employee ID, name, department, month, gross salary | Salary summary |
| `customers.xlsx` | Customer ID, name, city, email | Customer lookup |
| `sales_orders_2026.xlsx` | Order, customer, product, quantity, total, payment status, date | Unpaid orders |
| `inventory_products.xlsx` | Product ID, name, stock, reorder level, unit price | Low stock report |
| `supplier_invoices.xlsx` | Invoice and supplier IDs, amount, status, due date | Supplier invoice follow-up |
| `delivery_tracking_cod.xlsx` | Delivery, order, customer, amount, status, confirmation | Pending COD follow-up |
| `supplier_contracts.xlsx` | Supplier and contract IDs, start and expiration dates, terms | Contract review |
| `company_policies.xlsx` | Policy and details | Policy lookup |
| `company_profile.md` | Company overview | Company questions |
| `refund_policy.md` | Damaged product refund guidance | Refund answer |
| `delivery_zones.md` | Delivery zones and COD policy | Delivery context |

Use the Data Center to inspect example rows, or ask the rule-based agent about supported sample topics. These are demo records, not legal or operational advice.
