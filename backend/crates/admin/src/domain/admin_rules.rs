//! Business rules and types that do not touch the database or HTTP.

use platform::Failure;
use serde::Deserialize;
use serde_json::{json, Value};

pub type DomainApiError = Failure;

pub type DomainApiResult = Result<Value, DomainApiError>;

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

pub fn err(status: u16, code: &str, message: impl Into<String>) -> DomainApiError {
    Failure::new(status, json!({ "error": code, "message": message.into() }))
}

pub fn unauthorized() -> DomainApiError {
    err(401, "unauthorized", "Sign in to continue.")
}

pub fn invalid(message: impl Into<String>) -> DomainApiError {
    err(422, "invalid_request", message)
}

pub fn not_found() -> DomainApiError {
    err(404, "not_found", "Record not found.")
}

pub struct Admin {
    pub(crate) staff_id: String,
    pub(crate) branch_id: Option<String>,
}

pub fn is_uuid(value: &str) -> bool {
    let mut groups = value.split('-');
    for width in [8, 4, 4, 4, 12] {
        match groups.next() {
            Some(group) if group.len() == width && group.bytes().all(|b| b.is_ascii_hexdigit()) => {
            }
            _ => return false,
        }
    }
    groups.next().is_none()
}

pub fn uuid_or_invalid(value: &str, what: &str) -> Result<String, DomainApiError> {
    let value = value.trim();
    if is_uuid(value) {
        Ok(value.to_owned())
    } else {
        Err(invalid(format!("{what} must be a valid id.")))
    }
}

pub fn text<'a>(body: &'a Value, key: &str) -> Option<&'a str> {
    body.get(key).and_then(Value::as_str).map(str::trim)
}

pub fn text_or<'a>(body: &'a Value, key: &str, fallback: &'a str) -> &'a str {
    text(body, key).unwrap_or(fallback)
}

pub fn boolean(body: &Value, key: &str) -> Option<bool> {
    body.get(key).and_then(Value::as_bool)
}

pub fn integer(body: &Value, key: &str) -> Option<i64> {
    match body.get(key) {
        Some(Value::Number(n)) => n.as_i64().or_else(|| n.as_f64().map(|f| f.round() as i64)),
        Some(Value::String(s)) if !s.trim().is_empty() => {
            s.trim().parse::<f64>().ok().map(|f| f.round() as i64)
        }
        _ => None,
    }
}

pub fn number(body: &Value, key: &str) -> Option<f64> {
    match body.get(key) {
        Some(Value::Number(n)) => n.as_f64(),
        Some(Value::String(s)) if !s.trim().is_empty() => s.trim().parse::<f64>().ok(),
        _ => None,
    }
}

/// Optional id field: missing = None (leave unchanged is decided by caller), "" = clear.
pub fn optional_id(body: &Value, key: &str) -> Result<Option<Option<String>>, DomainApiError> {
    match body.get(key) {
        None => Ok(None),
        Some(Value::Null) => Ok(Some(None)),
        Some(Value::String(s)) if s.trim().is_empty() => Ok(Some(None)),
        Some(Value::String(s)) => Ok(Some(Some(uuid_or_invalid(s, key)?))),
        _ => Err(invalid(format!("{key} must be an id."))),
    }
}

pub fn slug(name: &str) -> String {
    let mut out = String::new();
    for ch in name.trim().chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch.to_ascii_lowercase());
        } else if !out.ends_with('_') && !out.is_empty() {
            out.push('_');
        }
    }
    out.trim_matches('_').to_owned()
}

pub fn currency_ok(code: &str) -> bool {
    code.len() == 3 && code.bytes().all(|b| b.is_ascii_uppercase())
}

pub fn hash_password(password: &str) -> Result<String, DomainApiError> {
    use argon2::password_hash::{rand_core::OsRng, PasswordHasher, SaltString};
    let salt = SaltString::generate(&mut OsRng);
    argon2::Argon2::default()
        .hash_password(password.as_bytes(), &salt)
        .map(|hash| hash.to_string())
        .map_err(|_| err(500, "unexpected", "The password could not be saved."))
}

pub struct AssignmentInput {
    pub(crate) role_id: String,
    pub(crate) department_id: String,
    pub(crate) branch_id: String,
}

pub fn parse_assignments(body: &Value) -> Result<Option<Vec<AssignmentInput>>, DomainApiError> {
    let Some(list) = body.get("assignments") else {
        return Ok(None);
    };
    let Some(items) = list.as_array() else {
        return Err(invalid("Assignments must be a list."));
    };
    let mut out = Vec::new();
    for item in items {
        let role_id = uuid_or_invalid(text(item, "role_id").unwrap_or(""), "Role")?;
        let department_id =
            uuid_or_invalid(text(item, "department_id").unwrap_or(""), "Department")?;
        let branch_id = uuid_or_invalid(text(item, "branch_id").unwrap_or(""), "Branch")?;
        if !out.iter().any(|a: &AssignmentInput| {
            a.role_id == role_id && a.department_id == department_id && a.branch_id == branch_id
        }) {
            out.push(AssignmentInput {
                role_id,
                department_id,
                branch_id,
            });
        }
    }
    if out.is_empty() {
        return Err(invalid(
            "Give the user at least one role, department and branch.",
        ));
    }
    Ok(Some(out))
}

#[derive(Deserialize)]
pub struct AuditQuery {
    #[serde(default)]
    pub(crate) action: String,
    #[serde(default)]
    pub(crate) entity_type: String,
    #[serde(default)]
    pub(crate) actor: String,
    #[serde(default)]
    pub(crate) branch_id: String,
    #[serde(default)]
    pub(crate) from: String,
    #[serde(default)]
    pub(crate) to: String,
    #[serde(default)]
    pub(crate) q: String,
    #[serde(default)]
    pub(crate) limit: Option<i64>,
}


// ---------------------------------------------------------------------------
// A.6 Records: leads, clients, proposals, payments, contracts
// ---------------------------------------------------------------------------

pub struct RecordKind {
    pub(crate) kind: &'static str,
    pub(crate) table: &'static str,
}

pub fn record_kind(kind: &str) -> Result<RecordKind, DomainApiError> {
    let (kind, table) = match kind {
        "leads" => ("leads", "leads"),
        "clients" => ("clients", "clients"),
        "proposals" => ("proposals", "proposals"),
        "payments" => ("payments", "payments"),
        "contracts" => ("contracts", "contracts"),
        "invoices" => ("invoices", "invoices"),
        _ => return Err(not_found()),
    };
    Ok(RecordKind { kind, table })
}


#[derive(Deserialize, Default)]
pub struct RecordQuery {
    #[serde(default)]
    pub(crate) branch_id: String,
    #[serde(default)]
    pub(crate) q: String,
    #[serde(default)]
    pub(crate) status: String,
}

pub fn allowed_statuses(kind: &str) -> &'static [&'static str] {
    match kind {
        "leads" => &["new", "contacted", "qualified", "converted", "lost"],
        "clients" => &["active", "on_hold", "completed", "closed"],
        "proposals" => &[
            "draft",
            "pending_approval",
            "approved",
            "sent",
            "viewed",
            "negotiation",
            "accepted",
            "rejected",
            "expired",
        ],
        "payments" => &[
            "pending",
            "succeeded",
            "failed",
            "refunded",
            "partially_refunded",
        ],
        "contracts" => &["draft", "sent", "signed", "active", "expired", "cancelled"],
        _ => &["draft", "issued", "partially_paid", "paid", "void"],
    }
}

pub fn price_minor(body: &Value) -> Option<i64> {
    number(body, "price").map(|p| (p * 100.0).round() as i64)
}

// ---------------------------------------------------------------------------
// A.7 Masterlists
// ---------------------------------------------------------------------------

pub struct MasterList {
    pub(crate) list: &'static str,
    pub(crate) table: &'static str,
}

pub fn master_list(list: &str) -> Result<MasterList, DomainApiError> {
    let (list, table) = match list {
        "document_types" => ("document_types", "document_types"),
        "stages" => ("stages", "stages"),
        "programs" => ("programs", "programs"),
        "schools" => ("schools", "schools"),
        "lead_sources" => ("lead_sources", "lead_sources"),
        "countries" => ("countries", "countries"),
        _ => return Err(not_found()),
    };
    Ok(MasterList { list, table })
}


pub fn price_minor_key(body: &Value, key: &str) -> Option<i64> {
    number(body, key).map(|p| (p * 100.0).round() as i64)
}

pub fn commission(body: &Value) -> Result<Option<f64>, DomainApiError> {
    match number(body, "commission_rate") {
        Some(v) if !(0.0..=100.0).contains(&v) => {
            Err(invalid("Commission rate must be between 0 and 100."))
        }
        other => Ok(other),
    }
}

// ---------------------------------------------------------------------------
// A.12 Reports and A.13 branches
// ---------------------------------------------------------------------------

#[derive(Deserialize, Default)]
pub struct ReportQuery {
    #[serde(default)]
    pub(crate) branch_id: String,
    #[serde(default)]
    pub(crate) from: String,
    #[serde(default)]
    pub(crate) to: String,
}

pub fn restorable(table: &str) -> bool {
    matches!(
        table,
        "staff_users"
            | "leads"
            | "lead_comments"
            | "lead_schedules"
            | "events"
            | "clients"
            | "client_applicants"
            | "client_notes"
            | "client_documents"
            | "proposal_templates"
            | "proposals"
            | "contracts"
            | "invoices"
            | "payments"
            | "conversations"
            | "messages"
            | "message_templates"
            | "tasks"
            | "calendar_events"
            | "schools"
            | "programs"
            | "services"
            | "packages"
            | "document_types"
            | "stages"
            | "lead_sources"
            | "partner_institutions"
    )
}

// ---------------------------------------------------------------------------
// A.11 and A.14 Exports: spreadsheet (CSV), Excel (.xlsx) and PDF
// ---------------------------------------------------------------------------

#[derive(Deserialize, Default)]
pub struct ExportQuery {
    #[serde(default)]
    pub(crate) dataset: String,
    #[serde(default)]
    pub(crate) format: String,
    #[serde(default)]
    pub(crate) branch_id: String,
    #[serde(default)]
    pub(crate) from: String,
    #[serde(default)]
    pub(crate) to: String,
}

pub struct Sheet {
    pub(crate) title: String,
    pub(crate) headers: Vec<String>,
    pub(crate) rows: Vec<Vec<String>>,
}

pub fn cell(row: &Value, key: &str) -> String {
    match row.get(key) {
        Some(Value::String(s)) => s.clone(),
        Some(Value::Null) | None => String::new(),
        Some(Value::Bool(b)) => {
            if *b {
                "yes".into()
            } else {
                "no".into()
            }
        }
        Some(Value::Number(n)) => {
            if let Some(f) = n.as_f64() {
                if f.fract() != 0.0 {
                    format!("{f:.2}")
                } else {
                    format!("{}", f as i64)
                }
            } else {
                n.to_string()
            }
        }
        Some(other) => other.to_string(),
    }
}

pub fn sheet_from(title: &str, headers: &[(&str, &str)], rows: &Value) -> Sheet {
    let rows = rows
        .as_array()
        .map(|list| {
            list.iter()
                .map(|row| headers.iter().map(|(key, _)| cell(row, key)).collect())
                .collect()
        })
        .unwrap_or_default();
    Sheet {
        title: title.to_owned(),
        headers: headers.iter().map(|(_, label)| label.to_string()).collect(),
        rows,
    }
}

pub fn stamp() -> String {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
        .to_string()
}

pub fn csv_escape(value: &str) -> String {
    if value.contains([',', '"', '\n', '\r']) {
        format!("\"{}\"", value.replace('"', "\"\""))
    } else {
        value.to_owned()
    }
}

pub fn csv_bytes(sheets: &[Sheet]) -> Vec<u8> {
    let mut out = String::from("\u{feff}");
    for (index, sheet) in sheets.iter().enumerate() {
        if sheets.len() > 1 {
            if index > 0 {
                out.push('\n');
            }
            out.push_str(&csv_escape(&sheet.title));
            out.push('\n');
        }
        out.push_str(
            &sheet
                .headers
                .iter()
                .map(|h| csv_escape(h))
                .collect::<Vec<_>>()
                .join(","),
        );
        out.push('\n');
        for row in &sheet.rows {
            out.push_str(
                &row.iter()
                    .map(|c| csv_escape(c))
                    .collect::<Vec<_>>()
                    .join(","),
            );
            out.push('\n');
        }
    }
    out.into_bytes()
}

pub fn xml_escape(value: &str) -> String {
    value
        .chars()
        .filter(|c| !c.is_control() || *c == '\n' || *c == '\t')
        .collect::<String>()
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

pub fn column_name(mut index: usize) -> String {
    let mut name = String::new();
    index += 1;
    while index > 0 {
        let rem = (index - 1) % 26;
        name.insert(0, (b'A' + rem as u8) as char);
        index = (index - 1) / 26;
    }
    name
}

pub fn sheet_xml(sheet: &Sheet) -> String {
    let mut xml = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<worksheet xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\"><sheetData>",
    );
    let mut write_row = |row_no: usize, values: &[String], bold: bool| {
        xml.push_str(&format!("<row r=\"{row_no}\">"));
        for (col, value) in values.iter().enumerate() {
            let reference = format!("{}{}", column_name(col), row_no);
            let style = if bold { " s=\"1\"" } else { "" };
            if !bold && !value.is_empty() && value.parse::<f64>().is_ok() {
                xml.push_str(&format!("<c r=\"{reference}\"{style}><v>{value}</v></c>"));
            } else {
                xml.push_str(&format!(
                    "<c r=\"{reference}\" t=\"inlineStr\"{style}><is><t xml:space=\"preserve\">{}</t></is></c>",
                    xml_escape(value)
                ));
            }
        }
        xml.push_str("</row>");
    };
    write_row(1, &sheet.headers, true);
    for (index, row) in sheet.rows.iter().enumerate() {
        write_row(index + 2, row, false);
    }
    xml.push_str("</sheetData></worksheet>");
    xml
}

pub fn sheet_name(title: &str, index: usize) -> String {
    let cleaned: String = title
        .chars()
        .filter(|c| !matches!(c, '[' | ']' | ':' | '*' | '?' | '/' | '\\'))
        .take(28)
        .collect();
    if cleaned.is_empty() {
        format!("Sheet{}", index + 1)
    } else {
        cleaned
    }
}

pub fn xlsx_bytes(sheets: &[Sheet]) -> Vec<u8> {
    let mut files: Vec<(String, Vec<u8>)> = Vec::new();
    let mut content_types = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\"><Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/><Default Extension=\"xml\" ContentType=\"application/xml\"/><Override PartName=\"/xl/workbook.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml\"/><Override PartName=\"/xl/styles.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.spreadsheetml.styles+xml\"/>",
    );
    let mut workbook = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<workbook xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\" xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\"><sheets>",
    );
    let mut rels = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">",
    );
    for (index, sheet) in sheets.iter().enumerate() {
        let n = index + 1;
        content_types.push_str(&format!(
            "<Override PartName=\"/xl/worksheets/sheet{n}.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml\"/>"
        ));
        workbook.push_str(&format!(
            "<sheet name=\"{}\" sheetId=\"{n}\" r:id=\"rId{n}\"/>",
            xml_escape(&sheet_name(&sheet.title, index))
        ));
        rels.push_str(&format!(
            "<Relationship Id=\"rId{n}\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet\" Target=\"worksheets/sheet{n}.xml\"/>"
        ));
        files.push((
            format!("xl/worksheets/sheet{n}.xml"),
            sheet_xml(sheet).into_bytes(),
        ));
    }
    let styles_id = sheets.len() + 1;
    rels.push_str(&format!(
        "<Relationship Id=\"rId{styles_id}\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles\" Target=\"styles.xml\"/>"
    ));
    content_types.push_str("</Types>");
    workbook.push_str("</sheets></workbook>");
    rels.push_str("</Relationships>");
    files.push(("xl/styles.xml".into(), "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<styleSheet xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\"><fonts count=\"2\"><font><sz val=\"11\"/><name val=\"Calibri\"/></font><font><b/><sz val=\"11\"/><name val=\"Calibri\"/></font></fonts><fills count=\"2\"><fill><patternFill patternType=\"none\"/></fill><fill><patternFill patternType=\"gray125\"/></fill></fills><borders count=\"1\"><border><left/><right/><top/><bottom/><diagonal/></border></borders><cellStyleXfs count=\"1\"><xf numFmtId=\"0\" fontId=\"0\" fillId=\"0\" borderId=\"0\"/></cellStyleXfs><cellXfs count=\"2\"><xf numFmtId=\"0\" fontId=\"0\" fillId=\"0\" borderId=\"0\" xfId=\"0\"/><xf numFmtId=\"0\" fontId=\"1\" fillId=\"0\" borderId=\"0\" xfId=\"0\" applyFont=\"1\"/></cellXfs></styleSheet>".as_bytes().to_vec()));
    files.push(("xl/workbook.xml".into(), workbook.into_bytes()));
    files.push(("xl/_rels/workbook.xml.rels".into(), rels.into_bytes()));
    files.push(("[Content_Types].xml".into(), content_types.into_bytes()));
    files.push((
        "_rels/.rels".into(),
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\"><Relationship Id=\"rId1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument\" Target=\"xl/workbook.xml\"/></Relationships>".as_bytes().to_vec(),
    ));
    zip_store(&files)
}

pub fn crc32(data: &[u8]) -> u32 {
    let mut crc = 0xffff_ffffu32;
    for byte in data {
        crc ^= *byte as u32;
        for _ in 0..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0xedb8_8320 & mask);
        }
    }
    !crc
}

/// Minimal ZIP writer (stored, no compression) for .xlsx files.
pub fn zip_store(files: &[(String, Vec<u8>)]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut central = Vec::new();
    for (name, data) in files {
        let offset = out.len() as u32;
        let crc = crc32(data);
        let size = data.len() as u32;
        out.extend_from_slice(&0x0403_4b50u32.to_le_bytes());
        out.extend_from_slice(&20u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&crc.to_le_bytes());
        out.extend_from_slice(&size.to_le_bytes());
        out.extend_from_slice(&size.to_le_bytes());
        out.extend_from_slice(&(name.len() as u16).to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(name.as_bytes());
        out.extend_from_slice(data);

        central.extend_from_slice(&0x0201_4b50u32.to_le_bytes());
        central.extend_from_slice(&20u16.to_le_bytes());
        central.extend_from_slice(&20u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&crc.to_le_bytes());
        central.extend_from_slice(&size.to_le_bytes());
        central.extend_from_slice(&size.to_le_bytes());
        central.extend_from_slice(&(name.len() as u16).to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u32.to_le_bytes());
        central.extend_from_slice(&offset.to_le_bytes());
        central.extend_from_slice(name.as_bytes());
    }
    let central_offset = out.len() as u32;
    let central_size = central.len() as u32;
    out.extend_from_slice(&central);
    out.extend_from_slice(&0x0605_4b50u32.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&(files.len() as u16).to_le_bytes());
    out.extend_from_slice(&(files.len() as u16).to_le_bytes());
    out.extend_from_slice(&central_size.to_le_bytes());
    out.extend_from_slice(&central_offset.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out
}

pub fn pdf_escape(value: &str) -> String {
    let mut out = String::new();
    for ch in value.chars() {
        match ch {
            '(' | ')' | '\\' => {
                out.push('\\');
                out.push(ch);
            }
            c if c.is_ascii() && !c.is_control() => out.push(c),
            _ => out.push('?'),
        }
    }
    out
}

/// Simple landscape A4 PDF tables in Helvetica.
pub fn pdf_bytes(sheets: &[Sheet]) -> Vec<u8> {
    let width = 842.0_f64;
    let height = 595.0_f64;
    let margin = 36.0_f64;
    let line = 16.0_f64;
    let mut pages: Vec<String> = Vec::new();
    for sheet in sheets {
        let cols = sheet.headers.len().max(1);
        let col_w = (width - margin * 2.0) / cols as f64;
        let max_chars = ((col_w / 5.2) as usize).max(4);
        let mut index = 0;
        loop {
            let mut content = String::new();
            content.push_str(&format!(
                "BT /F2 14 Tf {margin} {} Td ({}) Tj ET\n",
                height - margin - 6.0,
                pdf_escape(&sheet.title)
            ));
            let mut y = height - margin - 30.0;
            let draw = |content: &mut String, y: f64, values: &[String], bold: bool| {
                let font = if bold { "/F2" } else { "/F1" };
                for (col, value) in values.iter().enumerate() {
                    let text: String = value.chars().take(max_chars).collect();
                    content.push_str(&format!(
                        "BT {font} 9 Tf {} {} Td ({}) Tj ET\n",
                        margin + col as f64 * col_w,
                        y,
                        pdf_escape(&text)
                    ));
                }
                content.push_str(&format!(
                    "0.8 0.8 0.8 RG 0.5 w {margin} {} m {} {} l S\n",
                    y - 4.0,
                    width - margin,
                    y - 4.0
                ));
            };
            draw(&mut content, y, &sheet.headers, true);
            y -= line;
            let mut page_rows: Vec<&Vec<String>> = Vec::new();
            while index < sheet.rows.len() && y > margin {
                page_rows.push(&sheet.rows[index]);
                index += 1;
            }
            for row in &page_rows {
                draw(&mut content, y, row, false);
                y -= line;
            }
            if sheet.rows.is_empty() {
                content.push_str(&format!(
                    "BT /F1 9 Tf {margin} {y} Td (No records.) Tj ET\n"
                ));
            }
            pages.push(content);
            if index >= sheet.rows.len() {
                break;
            }
        }
    }
    if pages.is_empty() {
        pages.push(String::new());
    }
    let mut objects: Vec<Vec<u8>> = Vec::new();
    let page_count = pages.len();
    let kids: Vec<String> = (0..page_count)
        .map(|i| format!("{} 0 R", 5 + i * 2))
        .collect();
    objects.push(b"<< /Type /Catalog /Pages 2 0 R >>".to_vec());
    objects.push(
        format!(
            "<< /Type /Pages /Kids [{}] /Count {} >>",
            kids.join(" "),
            page_count
        )
        .into_bytes(),
    );
    objects.push(b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_vec());
    objects.push(b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica-Bold >>".to_vec());
    for (i, content) in pages.iter().enumerate() {
        let content_id = 6 + i * 2;
        objects.push(
            format!(
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {width} {height}] /Resources << /Font << /F1 3 0 R /F2 4 0 R >> >> /Contents {content_id} 0 R >>"
            )
            .into_bytes(),
        );
        let mut stream = format!("<< /Length {} >>\nstream\n", content.len()).into_bytes();
        stream.extend_from_slice(content.as_bytes());
        stream.extend_from_slice(b"\nendstream");
        objects.push(stream);
    }
    let mut out = b"%PDF-1.4\n".to_vec();
    let mut offsets = Vec::new();
    for (index, object) in objects.iter().enumerate() {
        offsets.push(out.len());
        out.extend_from_slice(format!("{} 0 obj\n", index + 1).as_bytes());
        out.extend_from_slice(object);
        out.extend_from_slice(b"\nendobj\n");
    }
    let xref = out.len();
    out.extend_from_slice(
        format!("xref\n0 {}\n0000000000 65535 f \n", objects.len() + 1).as_bytes(),
    );
    for offset in offsets {
        out.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
    }
    out.extend_from_slice(
        format!(
            "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n",
            objects.len() + 1
        )
        .as_bytes(),
    );
    out
}

// ---------------------------------------------------------------------------
// Staff access requests (from /auth/staff/request-access)
// ---------------------------------------------------------------------------

#[derive(Deserialize)]
pub struct AccessRequestQuery {
    #[serde(default)]
    pub(crate) status: Option<String>,
}

/// Splits the name typed on the request form into first and last name.
pub fn split_name(full_name: &str) -> (String, String) {
    let parts: Vec<&str> = full_name.split_whitespace().collect();
    match parts.len() {
        0 => ("Staff".to_owned(), "-".to_owned()),
        1 => (parts[0].to_owned(), parts[0].to_owned()),
        _ => (parts[0].to_owned(), parts[1..].join(" ")),
    }
}

/// Staff details an administrator edits on an access request before approving.
#[derive(Default)]
pub struct AccessRequestDetails {
    pub(crate) first_name: String,
    pub(crate) middle_name: Option<String>,
    pub(crate) last_name: String,
    pub(crate) email: String,
    pub(crate) phone: Option<String>,
    pub(crate) team: Option<String>,
    pub(crate) reason: Option<String>,
    pub(crate) role_id: Option<String>,
    pub(crate) department_id: Option<String>,
    pub(crate) branch_id: Option<String>,
}

pub fn clip(value: &str, max: usize) -> String {
    value.trim().chars().take(max).collect()
}

pub fn looks_like_email(email: &str) -> bool {
    if email.len() > 254
        || email.len() < 5
        || email.chars().any(|c| c.is_whitespace() || c.is_control())
    {
        return false;
    }
    match email.split_once('@') {
        Some((user, domain)) => !user.is_empty() && !domain.contains('@') && domain.contains('.'),
        None => false,
    }
}

/// What is still missing before the request can be approved, for a new account.
pub fn missing_access_request_details(d: &AccessRequestDetails) -> Vec<&'static str> {
    let mut missing = Vec::new();
    if d.first_name.is_empty() {
        missing.push("first name");
    }
    if d.last_name.is_empty() {
        missing.push("last name");
    }
    if !looks_like_email(&d.email) {
        missing.push("valid email");
    }
    if d.role_id.is_none() {
        missing.push("role");
    }
    if d.department_id.is_none() {
        missing.push("department");
    }
    if d.branch_id.is_none() {
        missing.push("branch");
    }
    missing
}
