//! The mockup template (`web/design/mockup/app.html`) shows the app's colours: a mockup that shows others gets a wrong
//! verdict. Checked here and not with the web tests, which also gate the site's deploy.

use std::collections::HashMap;
use std::fs;

use crate::ci::workspace_root;

/// In the template only.
const OWN: [&str; 2] = ["button", "tab_selected"];

/// `name -> hex` of one look (`.light` or `.dark`) of the template.
fn tokens(template: &str, look: &str) -> HashMap<String, String> {
    let block = template
        .split_once(&format!(".{look} {{"))
        .and_then(|(_, rest)| rest.split_once('}'))
        .expect("the look's block")
        .0;
    block
        .split(';')
        .filter_map(|line| line.trim().strip_prefix("--")?.split_once(": #"))
        .map(|(name, hex)| (name.replace('-', "_"), hex.trim().to_lowercase()))
        .collect()
}

/// The six digits of the first `rgb(0x......)` in a value.
fn hex(value: &str) -> Option<String> {
    let (_, rest) = value.split_once("rgb(0x")?;
    Some(rest.get(..6)?.to_lowercase())
}

/// The light value theme.rs gives a token, following one named constant.
fn light(theme: &str, name: &str) -> Option<String> {
    let field = format!("        {name}: ");
    let value = theme
        .lines()
        .find_map(|l| l.strip_prefix(&field))?
        .trim_end_matches(',');
    if value.starts_with("Rgba") {
        return hex(value);
    }
    let named = format!("const {value}: Rgba = ");
    hex(theme.lines().find_map(|l| l.strip_prefix(&named))?)
}

#[test]
fn the_mockup_template_has_the_colours_of_theme_rs() {
    let root = workspace_root();
    let theme = fs::read_to_string(root.join("crates/plodo-ui/src/theme.rs")).unwrap();
    let template = fs::read_to_string(root.join("../web/design/mockup/app.html")).unwrap();
    // `Rgba::in_dark` for the hand-picked values; a colour with none keeps its hue.
    let dark: HashMap<String, String> = theme
        .lines()
        .filter_map(|l| {
            let (from, to) = l.trim().strip_prefix("0x")?.split_once(" => 0x")?;
            Some((from.to_lowercase(), to.get(..6)?.to_lowercase()))
        })
        .collect();

    let (in_light, in_dark) = (tokens(&template, "light"), tokens(&template, "dark"));
    let names: Vec<&String> = in_light
        .keys()
        .filter(|n| !OWN.contains(&n.as_str()))
        .collect();
    assert!(names.len() > 15, "{names:?}");
    for name in names {
        let value = light(&theme, name).unwrap_or_else(|| panic!("{name} is not in theme.rs"));
        assert_eq!(in_light[name], value, "{name} in light");
        assert_eq!(
            in_dark.get(name),
            Some(dark.get(&value).unwrap_or(&value)),
            "{name} in dark"
        );
    }
}
