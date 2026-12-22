use super::*;

fn md(html: &str) -> String {
    markdown(html, 2, &|_, _| None)
}

#[test]
fn paragraphs_marks_and_breaks() {
    assert_eq!(
        md(
            "<p>One <strong>bold </strong>and <em>soft</em>.</p>\n<p>Two<br>lines &amp; caf&eacute;&nbsp;s</p>"
        ),
        "One **bold** and *soft*.\n\nTwo  \nlines & café s"
    );
    assert_eq!(
        md("Bare text<div>then a block</div>and more"),
        "Bare text\n\nthen a block\n\nand more"
    );
    assert_eq!(md("<p><b></b> </p><p>&nbsp;</p>"), "");
    assert_eq!(
        md("<span style='color:red'>red</span><code>a*b</code>"),
        "red`a*b`"
    );
}

#[test]
fn headings_keep_their_distance_from_the_top_one() {
    assert_eq!(
        md("<h3>A</h3><p>x</p><h4>B</h4><h3>C</h3>"),
        "## A\n\nx\n\n### B\n\n## C"
    );
    assert_eq!(
        markdown("<h1>A</h1><h6>B</h6>", 4, &|_, _| None),
        "#### A\n\n###### B"
    );
    // In a list or a quote a `#` line would cut the section it is in.
    assert_eq!(md("<ul><li><h2>A</h2>b</li></ul>"), "- **A**\n\n  b");
    assert_eq!(
        md("<blockquote><h2>A</h2><p>b</p></blockquote>"),
        "> **A**\n>\n> b"
    );
}

#[test]
fn text_never_turns_into_markup() {
    for (html, want) in [
        ("<p># not a heading</p>", "\\# not a heading"),
        ("<p>a<br># nor this</p>", "a  \n\\# nor this"),
        ("<p>- 1. x</p>", "\\- 1. x"),
        ("<p>12. x</p>", "12\\. x"),
        ("<p>&gt; [!gm] x</p>", "\\> \\[!gm] x"),
        ("<p>[[Edda]] and [a](b)</p>", "\\[\\[Edda]] and \\[a](b)"),
        (
            "<p>2 * 3 `x` snake_case _y_</p>",
            "2 \\* 3 \\`x\\` snake_case \\_y\\_",
        ),
        ("<p>%%gone%% &lt;b&gt; 1 < 2</p>", "\\%\\%gone\\%\\% \\<b> 1 < 2"),
        ("<p>a</p><p>===</p>", "a\n\n\\=\\=\\="),
        ("<p>a<br>---</p>", "a  \n\\---"),
        ("<p>see #tag and #1</p>", "see \\#tag and \\#1"),
    ] {
        assert_eq!(md(html), want, "{html}");
    }
    assert_eq!(plain("  # a\n* b "), "\\# a\n\\* b");
}

#[test]
fn lists_nest_whichever_way_they_are_written() {
    let good = "<ul><li>a<ul><li>b</li></ul></li><li>c</li></ul>";
    let loose = "<ul><li>a</li><ul><li>b</li></ul><li>c</ul>";
    assert_eq!(md(good), "- a\n  - b\n- c");
    assert_eq!(md(loose), "- a\n  - b\n- c");
    assert_eq!(
        md("<ol start=3><li><p>a</p><p>b</p></li><li>c</li></ol>"),
        "3. a\n\n   b\n4. c"
    );
    assert_eq!(
        md("<ul><li><input type=checkbox checked>done</li><li data-checked=false>not</li></ul>"),
        "- [x] done\n- [ ] not"
    );
}

#[test]
fn tables() {
    assert_eq!(
        md(
            "<table><thead><tr><th>A</th><th>B|C</th></tr></thead><tbody><tr><td><p>1</p><p>2</p></td></tr></tbody></table>"
        ),
        "| A | B\\|C |\n| --- | --- |\n| 1<br>2 |  |"
    );
    assert_eq!(
        md("<table><tr><td><p>Only</p><p>looks</p></td></tr></table>"),
        "Only\n\nlooks"
    );
}

#[test]
fn links_pictures_and_what_a_caller_does_with_them() {
    assert_eq!(
        md(
            "<a href='https://a.b/c d'>x </a>y <a href='javascript:no()'>z</a> <img src='https://a.b/p.png' alt='P'>"
        ),
        "[x](https://a.b/c%20d) y z ![P](https://a.b/p.png)"
    );
    let hook =
        |e: &Element, inner: &str| (e.attribute("data-id") == Some("7")).then(|| format!("[[Edda|{inner}]]"));
    assert_eq!(
        markdown(
            "<table><tr><td>a</td><td><a data-id=7>her</a></td></tr></table>",
            2,
            &hook
        ),
        "| a | [[Edda\\|her]] |\n| --- | --- |"
    );
}

#[test]
fn code_is_kept_as_it_is_and_scripts_are_not() {
    assert_eq!(
        md("<pre><code>a  b\n```\n&lt;c&gt;</code></pre>"),
        "```\na  b\n'''\n<c>\n```"
    );
    assert_eq!(
        md("<style>p{}</style><script>if (a<b) {}</script>x<!-- y -->"),
        "x"
    );
}

#[test]
fn broken_pages_keep_their_text() {
    assert_eq!(md("<p>a<p>b</i></div>c"), "a\n\nbc");
    assert_eq!(md("a <b>b"), "a **b**");
    assert_eq!(md("a <b"), "a");
    assert_eq!(md("1 <2 &nope; &"), "1 <2 &nope; &");
    let deep = format!("{}x{}", "<div>".repeat(5000), "</div>".repeat(5000));
    assert_eq!(md(&deep), "x");
    assert_eq!(md(&format!("{}x", "<b>".repeat(5000))).trim_matches('*'), "x");
}
