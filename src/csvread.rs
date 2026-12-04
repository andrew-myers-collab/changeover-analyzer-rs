//! Small CSV reader: comma, double quote, "" inside quotes, CR, LF or CRLF.
//! A blank line gives an empty row; the caller decides what to do with it.

pub fn parse(text: &str) -> Vec<Vec<String>> {
    let chars: Vec<char> = text.chars().collect();
    let mut rows: Vec<Vec<String>> = Vec::new();
    let mut row: Vec<String> = Vec::new();
    let mut field = String::new();
    let mut in_quotes = false;
    let mut at_field_start = true;
    let mut line_has_content = false;
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if in_quotes {
            if c == '"' {
                if i + 1 < chars.len() && chars[i + 1] == '"' {
                    field.push('"');
                    i += 2;
                    continue;
                }
                in_quotes = false;
            } else {
                field.push(c);
            }
            i += 1;
            continue;
        }
        if c == '"' && at_field_start {
            in_quotes = true;
            at_field_start = false;
            line_has_content = true;
        } else if c == ',' {
            row.push(field.clone());
            field.clear();
            at_field_start = true;
            line_has_content = true;
        } else if c == '\r' || c == '\n' {
            if c == '\r' && i + 1 < chars.len() && chars[i + 1] == '\n' {
                i += 1;
            }
            if line_has_content {
                row.push(field.clone());
            }
            rows.push(row);
            row = Vec::new();
            field.clear();
            at_field_start = true;
            line_has_content = false;
        } else {
            field.push(c);
            at_field_start = false;
            line_has_content = true;
        }
        i += 1;
    }
    if line_has_content {
        row.push(field);
        rows.push(row);
    }
    rows
}
