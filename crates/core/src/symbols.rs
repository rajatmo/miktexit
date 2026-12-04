//! The symbol table: LaTeX control words that stand for a single glyph.
//!
//! Each entry maps a command name (without the backslash) to the Unicode
//! character an OpenType math font draws it with, plus the TeX atom class
//! that decides the spacing around it.

mod more;

/// TeX atom classes, used for inter-atom spacing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Class {
    Ord,
    /// Large operator such as `\sum` or `\int`.
    Op,
    Bin,
    Rel,
    Open,
    Close,
    Punct,
    Inner,
}

/// Where scripts go on a large operator in display style.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Limits {
    /// Not a large operator.
    None,
    /// Above and below in display style (`\sum`).
    Display,
    /// Always to the side (`\int`).
    Side,
}

#[derive(Debug, Clone, Copy)]
pub struct Symbol {
    pub name: &'static str,
    pub ch: char,
    pub class: Class,
    pub limits: Limits,
    /// LaTeX package needed beyond the kernel, if any.
    pub package: Option<&'static str>,
}

const fn ord(name: &'static str, ch: char) -> Symbol {
    Symbol { name, ch, class: Class::Ord, limits: Limits::None, package: None }
}
const fn bin(name: &'static str, ch: char) -> Symbol {
    Symbol { name, ch, class: Class::Bin, limits: Limits::None, package: None }
}
const fn rel(name: &'static str, ch: char) -> Symbol {
    Symbol { name, ch, class: Class::Rel, limits: Limits::None, package: None }
}
const fn open(name: &'static str, ch: char) -> Symbol {
    Symbol { name, ch, class: Class::Open, limits: Limits::None, package: None }
}
const fn close(name: &'static str, ch: char) -> Symbol {
    Symbol { name, ch, class: Class::Close, limits: Limits::None, package: None }
}
const fn punct(name: &'static str, ch: char) -> Symbol {
    Symbol { name, ch, class: Class::Punct, limits: Limits::None, package: None }
}
const fn inner(name: &'static str, ch: char) -> Symbol {
    Symbol { name, ch, class: Class::Inner, limits: Limits::None, package: None }
}
const fn bigop(name: &'static str, ch: char) -> Symbol {
    Symbol { name, ch, class: Class::Op, limits: Limits::Display, package: None }
}
const fn integral(name: &'static str, ch: char) -> Symbol {
    Symbol { name, ch, class: Class::Op, limits: Limits::Side, package: None }
}
const fn ams(mut s: Symbol) -> Symbol {
    s.package = Some("amssymb");
    s
}
/// A symbol of a package that is loaded only when the symbol is used.
const fn pk(mut s: Symbol, package: &'static str) -> Symbol {
    s.package = Some(package);
    s
}
const fn amsmath(mut s: Symbol) -> Symbol {
    s.package = Some("amsmath");
    s
}

pub static SYMBOLS: &[Symbol] = &[
    // --- Greek, lowercase ---------------------------------------------------
    ord("alpha", 'α'), ord("beta", 'β'), ord("gamma", 'γ'), ord("delta", 'δ'),
    ord("epsilon", 'ϵ'), ord("varepsilon", 'ε'), ord("zeta", 'ζ'), ord("eta", 'η'),
    ord("theta", 'θ'), ord("vartheta", 'ϑ'), ord("iota", 'ι'), ord("kappa", 'κ'),
    ams(ord("varkappa", 'ϰ')), ord("lambda", 'λ'), ord("mu", 'μ'), ord("nu", 'ν'),
    ord("xi", 'ξ'), ord("pi", 'π'), ord("varpi", 'ϖ'), ord("rho", 'ρ'),
    ord("varrho", 'ϱ'), ord("sigma", 'σ'), ord("varsigma", 'ς'), ord("tau", 'τ'),
    ord("upsilon", 'υ'), ord("phi", 'ϕ'), ord("varphi", 'φ'), ord("chi", 'χ'),
    ord("psi", 'ψ'), ord("omega", 'ω'), ams(ord("digamma", 'ϝ')),
    // --- Greek, uppercase ---------------------------------------------------
    ord("Gamma", 'Γ'), ord("Delta", 'Δ'), ord("Theta", 'Θ'), ord("Lambda", 'Λ'),
    ord("Xi", 'Ξ'), ord("Pi", 'Π'), ord("Sigma", 'Σ'), ord("Upsilon", 'Υ'),
    ord("Phi", 'Φ'), ord("Psi", 'Ψ'), ord("Omega", 'Ω'),
    // --- Ordinary symbols ---------------------------------------------------
    ord("infty", '∞'), ord("partial", '∂'), ord("nabla", '∇'), ord("forall", '∀'),
    ord("exists", '∃'), ams(ord("nexists", '∄')), ord("emptyset", '∅'),
    ams(ord("varnothing", '∅')), ord("hbar", 'ℏ'), ams(ord("hslash", 'ℏ')),
    ord("ell", 'ℓ'), ord("wp", '℘'), ord("Re", 'ℜ'), ord("Im", 'ℑ'),
    ord("aleph", 'ℵ'), ams(ord("beth", 'ℶ')), ams(ord("gimel", 'ℷ')),
    ams(ord("daleth", 'ℸ')), ord("imath", 'ı'), ord("jmath", 'ȷ'),
    ord("prime", '′'), ord("angle", '∠'), ams(ord("measuredangle", '∡')),
    ams(ord("sphericalangle", '∢')), ord("top", '⊤'), ord("bot", '⊥'),
    ord("neg", '¬'), ord("lnot", '¬'), ord("flat", '♭'), ord("natural", '♮'),
    ord("sharp", '♯'), ord("surd", '√'), ord("triangle", '△'),
    ord("clubsuit", '♣'), ord("diamondsuit", '♢'), ord("heartsuit", '♡'),
    ord("spadesuit", '♠'), ams(ord("square", '□')), ams(ord("Box", '□')),
    ams(ord("blacksquare", '■')), ams(ord("lozenge", '◊')),
    ams(ord("blacklozenge", '⧫')), ams(ord("bigstar", '★')),
    ams(ord("complement", '∁')), ams(ord("eth", 'ð')), ams(ord("mho", '℧')),
    ams(ord("backprime", '‵')), ams(ord("checkmark", '✓')),
    ams(ord("maltese", '✠')), ams(ord("circledR", '®')), ams(ord("circledS", 'Ⓢ')),
    ams(ord("vartriangle", '△')), ams(ord("triangledown", '▽')),
    ams(ord("blacktriangle", '▲')), ams(ord("blacktriangledown", '▼')),
    ams(ord("diagup", '╱')), ams(ord("diagdown", '╲')),
    ord("dag", '†'), ord("ddag", '‡'), ord("S", '§'), ord("P", '¶'),
    ord("pounds", '£'), ord("copyright", '©'), pk(ord("degree", '°'), "gensymb"),
    ord("backslash", '\\'), ord("textbackslash", '\\'), pk(ord("mathcircumflex", '^'), "mathcircumflex"),
    ord("textasciicircum", '^'), ord("textasciitilde", '~'),
    ord("textless", '<'), ord("textgreater", '>'), ord("textbar", '|'),
    ord("vert", '|'), ord("Vert", '‖'), ord("|", '‖'),
    // Drawn over the sign that follows it; the layout knows it by name.
    rel("not", '/'),
    // --- Dots (inner atoms) -------------------------------------------------
    inner("ldots", '…'), inner("cdots", '⋯'), inner("dots", '…'),
    amsmath(inner("dotsc", '…')), amsmath(inner("dotsb", '⋯')),
    amsmath(inner("dotsm", '⋯')), amsmath(inner("dotsi", '⋯')),
    amsmath(inner("dotso", '…')), ord("vdots", '⋮'), inner("ddots", '⋱'),
    pk(inner("iddots", '⋰'), "mathdots"),
    // --- Binary operators ---------------------------------------------------
    bin("pm", '±'), bin("mp", '∓'), bin("times", '×'), bin("div", '÷'),
    bin("cdot", '⋅'), bin("ast", '∗'), bin("star", '⋆'), bin("circ", '∘'),
    bin("bullet", '∙'), bin("cap", '∩'), bin("cup", '∪'), bin("uplus", '⊎'),
    bin("sqcap", '⊓'), bin("sqcup", '⊔'), bin("vee", '∨'), bin("lor", '∨'),
    bin("wedge", '∧'), bin("land", '∧'), bin("setminus", '∖'), bin("wr", '≀'),
    bin("diamond", '⋄'), bin("bigtriangleup", '△'), bin("bigtriangledown", '▽'),
    bin("triangleleft", '◁'), bin("triangleright", '▷'), bin("oplus", '⊕'),
    bin("ominus", '⊖'), bin("otimes", '⊗'), bin("oslash", '⊘'), bin("odot", '⊙'),
    bin("bigcirc", '◯'), bin("dagger", '†'), bin("ddagger", '‡'), bin("amalg", '⨿'),
    ams(bin("dotplus", '∔')), ams(bin("smallsetminus", '∖')), ams(bin("Cap", '⋒')),
    ams(bin("Cup", '⋓')), ams(bin("barwedge", '⊼')), ams(bin("veebar", '⊻')),
    ams(bin("doublebarwedge", '⩞')), ams(bin("boxminus", '⊟')),
    ams(bin("boxtimes", '⊠')), ams(bin("boxdot", '⊡')), ams(bin("boxplus", '⊞')),
    ams(bin("divideontimes", '⋇')), ams(bin("ltimes", '⋉')), ams(bin("rtimes", '⋊')),
    ams(bin("leftthreetimes", '⋋')), ams(bin("rightthreetimes", '⋌')),
    ams(bin("curlywedge", '⋏')), ams(bin("curlyvee", '⋎')),
    ams(bin("circleddash", '⊝')), ams(bin("circledast", '⊛')),
    ams(bin("circledcirc", '⊚')), ams(bin("centerdot", '⋅')),
    ams(bin("intercal", '⊺')),
    // --- Relations ----------------------------------------------------------
    rel("leq", '≤'), rel("le", '≤'), rel("geq", '≥'), rel("ge", '≥'),
    rel("neq", '≠'), rel("ne", '≠'), rel("equiv", '≡'), rel("sim", '∼'),
    rel("simeq", '≃'), rel("approx", '≈'), rel("cong", '≅'), rel("propto", '∝'),
    rel("prec", '≺'), rel("succ", '≻'), rel("preceq", '⪯'), rel("succeq", '⪰'),
    rel("ll", '≪'), rel("gg", '≫'), rel("subset", '⊂'), rel("supset", '⊃'),
    rel("subseteq", '⊆'), rel("supseteq", '⊇'), rel("sqsubseteq", '⊑'),
    rel("sqsupseteq", '⊒'), rel("in", '∈'), rel("ni", '∋'), rel("owns", '∋'),
    rel("notin", '∉'), rel("vdash", '⊢'), rel("dashv", '⊣'), rel("models", '⊨'),
    rel("perp", '⟂'), rel("mid", '∣'), rel("parallel", '∥'), rel("asymp", '≍'),
    rel("bowtie", '⋈'), rel("smile", '⌣'), rel("frown", '⌢'), rel("doteq", '≐'),
    ams(rel("leqslant", '⩽')), ams(rel("geqslant", '⩾')), ams(rel("lesssim", '≲')),
    ams(rel("gtrsim", '≳')), ams(rel("lessapprox", '⪅')), ams(rel("gtrapprox", '⪆')),
    ams(rel("lll", '⋘')), ams(rel("ggg", '⋙')), ams(rel("lessgtr", '≶')),
    ams(rel("gtrless", '≷')), ams(rel("leqq", '≦')), ams(rel("geqq", '≧')),
    ams(rel("subseteqq", '⫅')), ams(rel("supseteqq", '⫆')),
    ams(rel("sqsubset", '⊏')), ams(rel("sqsupset", '⊐')), ams(rel("Subset", '⋐')),
    ams(rel("Supset", '⋑')), ams(rel("subsetneq", '⊊')), ams(rel("supsetneq", '⊋')),
    ams(rel("nsubseteq", '⊈')), ams(rel("nsupseteq", '⊉')), ams(rel("nleq", '≰')),
    ams(rel("ngeq", '≱')), ams(rel("nless", '≮')), ams(rel("ngtr", '≯')),
    ams(rel("nmid", '∤')), ams(rel("nparallel", '∦')), ams(rel("nsim", '≁')),
    ams(rel("ncong", '≇')), ams(rel("nprec", '⊀')), ams(rel("nsucc", '⊁')),
    ams(rel("approxeq", '≊')), ams(rel("thicksim", '∼')), ams(rel("thickapprox", '≈')),
    ams(rel("backsim", '∽')), ams(rel("eqsim", '≂')), ams(rel("triangleq", '≜')),
    ams(rel("circeq", '≗')), ams(rel("bumpeq", '≏')), ams(rel("Bumpeq", '≎')),
    ams(rel("doteqdot", '≑')), ams(rel("risingdotseq", '≓')),
    ams(rel("fallingdotseq", '≒')), ams(rel("eqcirc", '≖')),
    ams(rel("vDash", '⊨')), ams(rel("Vdash", '⊩')), ams(rel("Vvdash", '⊪')),
    ams(rel("nvdash", '⊬')), ams(rel("nvDash", '⊭')), ams(rel("therefore", '∴')),
    ams(rel("because", '∵')), ams(rel("between", '≬')), ams(rel("pitchfork", '⋔')),
    ams(rel("vartriangleleft", '⊲')), ams(rel("vartriangleright", '⊳')),
    ams(rel("trianglelefteq", '⊴')), ams(rel("trianglerighteq", '⊵')),
    ams(rel("precsim", '≾')), ams(rel("succsim", '≿')), ams(rel("preccurlyeq", '≼')),
    ams(rel("succcurlyeq", '≽')), ams(rel("shortmid", '∣')),
    ams(rel("shortparallel", '∥')), ams(rel("varpropto", '∝')),
    ams(rel("backepsilon", '϶')), ams(rel("multimap", '⊸')),
    // --- Arrows (relations) -------------------------------------------------
    rel("leftarrow", '←'), rel("gets", '←'), rel("rightarrow", '→'), rel("to", '→'),
    rel("leftrightarrow", '↔'), rel("uparrow", '↑'), rel("downarrow", '↓'),
    rel("updownarrow", '↕'), rel("Leftarrow", '⇐'), rel("Rightarrow", '⇒'),
    rel("Leftrightarrow", '⇔'), rel("Uparrow", '⇑'), rel("Downarrow", '⇓'),
    rel("Updownarrow", '⇕'), rel("longleftarrow", '⟵'), rel("longrightarrow", '⟶'),
    rel("longleftrightarrow", '⟷'), rel("Longleftarrow", '⟸'),
    rel("Longrightarrow", '⟹'), rel("Longleftrightarrow", '⟺'), rel("iff", '⟺'),
    rel("implies", '⟹'), rel("impliedby", '⟸'), rel("mapsto", '↦'),
    rel("longmapsto", '⟼'), rel("hookleftarrow", '↩'), rel("hookrightarrow", '↪'),
    rel("leftharpoonup", '↼'), rel("leftharpoondown", '↽'),
    rel("rightharpoonup", '⇀'), rel("rightharpoondown", '⇁'),
    rel("rightleftharpoons", '⇌'), rel("nearrow", '↗'), rel("searrow", '↘'),
    rel("swarrow", '↙'), rel("nwarrow", '↖'), rel("leadsto", '⇝'),
    ams(rel("leftrightarrows", '⇆')), ams(rel("rightleftarrows", '⇄')),
    ams(rel("leftleftarrows", '⇇')), ams(rel("rightrightarrows", '⇉')),
    ams(rel("upuparrows", '⇈')), ams(rel("downdownarrows", '⇊')),
    ams(rel("twoheadleftarrow", '↞')), ams(rel("twoheadrightarrow", '↠')),
    ams(rel("leftarrowtail", '↢')), ams(rel("rightarrowtail", '↣')),
    ams(rel("looparrowleft", '↫')), ams(rel("looparrowright", '↬')),
    ams(rel("curvearrowleft", '↶')), ams(rel("curvearrowright", '↷')),
    ams(rel("circlearrowleft", '↺')), ams(rel("circlearrowright", '↻')),
    ams(rel("Lsh", '↰')), ams(rel("Rsh", '↱')), ams(rel("rightsquigarrow", '⇝')),
    ams(rel("leftrightsquigarrow", '↭')), ams(rel("nleftarrow", '↚')),
    ams(rel("nrightarrow", '↛')), ams(rel("nleftrightarrow", '↮')),
    ams(rel("nLeftarrow", '⇍')), ams(rel("nRightarrow", '⇏')),
    ams(rel("nLeftrightarrow", '⇎')), ams(rel("Lleftarrow", '⇚')),
    ams(rel("Rrightarrow", '⇛')), ams(rel("dashrightarrow", '⇢')),
    ams(rel("dashleftarrow", '⇠')), ams(rel("upharpoonleft", '↿')),
    ams(rel("upharpoonright", '↾')), ams(rel("downharpoonleft", '⇃')),
    ams(rel("downharpoonright", '⇂')), ams(rel("leftrightharpoons", '⇋')),
    // --- Large operators ----------------------------------------------------
    bigop("sum", '∑'), bigop("prod", '∏'), bigop("coprod", '∐'),
    bigop("bigcap", '⋂'), bigop("bigcup", '⋃'), bigop("bigsqcup", '⨆'),
    bigop("bigvee", '⋁'), bigop("bigwedge", '⋀'), bigop("bigoplus", '⨁'),
    bigop("bigotimes", '⨂'), bigop("bigodot", '⨀'), bigop("biguplus", '⨄'),
    integral("int", '∫'), integral("oint", '∮'), integral("smallint", '∫'),
    amsmath(integral("iint", '∬')), amsmath(integral("iiint", '∭')),
    amsmath(integral("iiiint", '⨌')), pk(integral("oiint", '∯'), "esint"),
    // --- Delimiters ---------------------------------------------------------
    open("lbrace", '{'), close("rbrace", '}'), open("{", '{'), close("}", '}'),
    open("langle", '⟨'), close("rangle", '⟩'), open("lceil", '⌈'),
    close("rceil", '⌉'), open("lfloor", '⌊'), close("rfloor", '⌋'),
    open("lbrack", '['), close("rbrack", ']'), open("lvert", '|'),
    close("rvert", '|'), open("lVert", '‖'), close("rVert", '‖'),
    ams(open("ulcorner", '⌜')), ams(close("urcorner", '⌝')),
    ams(open("llcorner", '⌞')), ams(close("lrcorner", '⌟')),
    open("lgroup", '⟮'), close("rgroup", '⟯'),
    // --- Punctuation and escaped characters ---------------------------------
    punct("colon", ':'), punct("ldotp", '.'), punct("cdotp", '⋅'),
    ord("%", '%'), ord("$", '$'), ord("#", '#'), ord("&", '&'), ord("_", '_'),
    ord("mathdollar", '$'), ord("mathsection", '§'), ord("mathparagraph", '¶'),
];

/// Operator names set upright, e.g. `\sin`. The bool is "takes limits in
/// display style" (as `\lim` does).
pub static FUNCTIONS: &[(&str, bool)] = &[
    ("arccos", false), ("arcsin", false), ("arctan", false), ("arg", false),
    ("cos", false), ("cosh", false), ("cot", false), ("coth", false),
    ("csc", false), ("deg", false), ("det", true), ("dim", false),
    ("exp", false), ("gcd", true), ("hom", false), ("inf", true),
    ("ker", false), ("lg", false), ("lim", true), ("liminf", true),
    ("limsup", true), ("ln", false), ("log", false), ("max", true),
    ("min", true), ("Pr", true), ("sec", false), ("sin", false),
    ("sinh", false), ("sup", true), ("tan", false), ("tanh", false),
    ("bmod", false),
];

/// Every symbol: the common ones first, then the rarer ones.
pub fn all() -> impl Iterator<Item = &'static Symbol> {
    SYMBOLS.iter().chain(more::MORE)
}

/// Looks up a symbol by command name (without the backslash).
pub fn lookup(name: &str) -> Option<&'static Symbol> {
    use std::collections::HashMap;
    use std::sync::OnceLock;
    static INDEX: OnceLock<HashMap<&'static str, &'static Symbol>> = OnceLock::new();
    INDEX
        .get_or_init(|| all().map(|s| (s.name, s)).collect())
        .get(name)
        .copied()
}

/// Returns `Some(takes_limits)` if `name` is an operator name like `sin`.
pub fn function(name: &str) -> Option<bool> {
    FUNCTIONS.iter().find(|(n, _)| *n == name).map(|(_, l)| *l)
}

/// Atom class of a plain typed character.
pub fn char_class(ch: char) -> Class {
    match ch {
        '+' | '-' | '*' | '−' => Class::Bin,
        '=' | '<' | '>' | ':' => Class::Rel,
        '(' | '[' => Class::Open,
        ')' | ']' | '!' | '?' => Class::Close,
        ',' | ';' => Class::Punct,
        _ => Class::Ord,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_unique() {
        let mut seen = std::collections::HashSet::new();
        for s in all() {
            assert!(seen.insert(s.name), "duplicate symbol {}", s.name);
        }
    }

    #[test]
    fn lookup_finds_common_symbols() {
        assert_eq!(lookup("alpha").unwrap().ch, 'α');
        assert_eq!(lookup("sum").unwrap().limits, Limits::Display);
        assert_eq!(lookup("int").unwrap().limits, Limits::Side);
        assert!(lookup("notacommand").is_none());
        assert_eq!(function("lim"), Some(true));
    }
}
