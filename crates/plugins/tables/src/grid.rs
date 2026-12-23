//! The table's cells apart from how they are drawn: which there are, which are chosen, and rows
//! coming in from a spreadsheet and going out to one.

/// A line of the table.
#[derive(Clone, Debug, PartialEq)]
pub enum Line {
    /// The heading of a group, and how many are in it.
    Group { title: String, count: usize },
    /// A note, by its path.
    Note(String),
    /// Where a new one is typed.
    New,
}

/// The row a new note is typed in.
pub const NEW: &str = "new";
/// The column of the notes' names.
pub const NAME: &str = "name";

impl Line {
    pub fn key(&self) -> String {
        match self {
            Line::Group { title, .. } => format!("group:{title}"),
            Line::Note(rel) => rel.clone(),
            Line::New => NEW.into(),
        }
    }
}

/// A cell: the row's key and the column's field.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Cell {
    pub row: String,
    pub field: String,
}

impl Cell {
    pub fn new(row: impl Into<String>, field: impl Into<String>) -> Cell {
        Cell {
            row: row.into(),
            field: field.into(),
        }
    }

    /// As the table widget names it.
    pub fn read(key: &str) -> Option<Cell> {
        let (row, field) = key.rsplit_once('\t')?;
        Some(Cell::new(row, field))
    }

    pub fn key(&self) -> String {
        format!("{}\t{}", self.row, self.field)
    }
}

/// The cells between two corners.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Block {
    /// The notes, by path, from the top.
    pub rows: Vec<String>,
    /// From the left.
    pub fields: Vec<String>,
}

impl Block {
    /// The block with these corners. The headings between its rows aren't in it.
    pub fn between(lines: &[Line], fields: &[String], a: &Cell, b: &Cell) -> Option<Block> {
        let row = |c: &Cell| lines.iter().position(|l| l.key() == c.row);
        let col = |c: &Cell| fields.iter().position(|f| *f == c.field);
        let (r, s) = (row(a)?, row(b)?);
        let (c, d) = (col(a)?, col(b)?);
        let rows = lines[r.min(s)..=r.max(s)].iter().filter_map(|l| match l {
            Line::Note(rel) => Some(rel.clone()),
            _ => None,
        });
        Some(Block {
            rows: rows.collect(),
            fields: fields[c.min(d)..=c.max(d)].to_vec(),
        })
    }

    pub fn count(&self) -> usize {
        self.rows.len() * self.fields.len()
    }

    pub fn cells(&self) -> impl Iterator<Item = Cell> + '_ {
        let of = |r: &String| {
            self.fields
                .iter()
                .map(|f| Cell::new(r.clone(), f.clone()))
                .collect::<Vec<_>>()
        };
        self.rows.iter().flat_map(of)
    }
}

/// Rows as a spreadsheet puts them on the clipboard: a line each, with tabs between, and what has a
/// line end or a quote of its own in quotes.
pub fn read_rows(text: &str) -> Vec<Vec<String>> {
    let text = text.replace("\r\n", "\n").replace('\r', "\n");
    let mut rows: Vec<Vec<String>> = vec![vec![String::new()]];
    let mut chars = text.chars().peekable();
    let mut quoted = false;
    while let Some(c) = chars.next() {
        let cells = rows.last_mut().expect("starts with one");
        let cell = cells.last_mut().expect("each starts with one");
        match c {
            '"' if quoted && chars.peek() == Some(&'"') => {
                chars.next();
                cell.push('"');
            }
            '"' if quoted => quoted = false,
            '"' if cell.is_empty() && closes(&chars) => quoted = true,
            '\n' if quoted => cell.push(' '),
            '\t' if !quoted => cells.push(String::new()),
            '\n' => rows.push(vec![String::new()]),
            c => cell.push(c),
        }
    }
    // The line end after the last row is no row.
    if rows.len() > 1 && rows.last().is_some_and(|r| r.iter().all(String::is_empty)) {
        rows.pop();
    }
    rows
}

/// Whether a quote opened here is closed at the end of its cell. A name that only starts with one
/// (`"Red" Edda`) keeps it.
fn closes(rest: &std::iter::Peekable<std::str::Chars>) -> bool {
    let mut rest = rest.clone();
    while let Some(c) = rest.next() {
        if c == '"' {
            match rest.peek() {
                Some('"') => {
                    rest.next();
                }
                next => return matches!(next, None | Some('\t' | '\n')),
            }
        }
    }
    false
}

/// Rows for a spreadsheet to take.
pub fn write_rows(rows: &[Vec<String>]) -> String {
    let cell = |c: &String| match c.contains(['\t', '\n']) || c.starts_with('"') {
        true => format!("\"{}\"", c.replace('"', "\"\"")),
        false => c.clone(),
    };
    let line = |r: &Vec<String>| r.iter().map(cell).collect::<Vec<_>>().join("\t");
    rows.iter().map(line).collect::<Vec<_>>().join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rows_come_and_go_as_a_spreadsheet_has_them() {
        let rows = read_rows("Edda\t41\r\n\"Red\" Bram\t\"two\nlines\"\r\n\t\"say \"\"hi\"\"\"\r\n");
        assert_eq!(
            rows,
            [["Edda", "41"], ["\"Red\" Bram", "two lines"], ["", "say \"hi\""]]
        );
        assert_eq!(read_rows(&write_rows(&rows)), rows);
        assert_eq!(read_rows("one"), [["one"]]);
        assert_eq!(read_rows("a\n\nb"), [["a"], [""], ["b"]]);
    }

    #[test]
    fn a_block_skips_the_headings_in_it() {
        let group = |t: &str| Line::Group {
            title: t.into(),
            count: 1,
        };
        let lines = [
            group("x"),
            Line::Note("A.md".into()),
            group("y"),
            Line::Note("B.md".into()),
            Line::New,
        ];
        let fields = ["name", "age", "job"].map(String::from);
        let b = Block::between(
            &lines,
            &fields,
            &Cell::new("B.md", "job"),
            &Cell::new("A.md", "age"),
        )
        .unwrap();
        assert_eq!(
            (b.rows.join(" "), b.fields.join(" ")),
            ("A.md B.md".into(), "age job".into())
        );
        assert_eq!(b.count(), 4);
        assert!(
            Block::between(
                &lines,
                &fields,
                &Cell::new("gone.md", "job"),
                &Cell::new("A.md", "age")
            )
            .is_none()
        );
    }
}
