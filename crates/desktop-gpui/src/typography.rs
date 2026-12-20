//! Desktop text roles mirror src/styles/tokens.css. Window geometry and hit targets
//! stay in logical pixels when the user changes text preferences.
use gpui_kit::{px, App, Global, Pixels};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TypeScale {
    pub page: Pixels,
    pub section: Pixels,
    pub body: Pixels,
    pub label: Pixels,
    pub control: Pixels,
    pub meta: Pixels,
    pub metric: Pixels,
    pub gauge: Pixels,
    pub subtitle: Pixels,
}
impl Global for TypeScale {}
impl TypeScale {
    pub fn for_setting(name: &str) -> Self {
        let [page, section, body, label, control, meta, metric, gauge, subtitle] = match name {
            "larger" => [24., 14., 13., 12.5, 12., 11.5, 28., 21., 17.],
            "large" => [25., 15., 14., 13., 13., 12., 29., 22., 18.],
            _ => [23., 13., 12.5, 12., 11.5, 11., 27., 20., 16.],
        }
        .map(px);
        Self {
            page,
            section,
            body,
            label,
            control,
            meta,
            metric,
            gauge,
            subtitle,
        }
    }
    pub fn install(name: &str, cx: &mut App) {
        let next = Self::for_setting(name);
        if cx.try_global::<Self>() != Some(&next) {
            cx.set_global(next);
        }
    }
}
pub fn fonts(cx: &App) -> TypeScale {
    *cx.global::<TypeScale>()
}

#[cfg(test)]
mod tests {
    use super::TypeScale;
    #[test]
    fn sizes_match_existing_desktop_roles() {
        let css = include_str!("../../../src/styles/tokens.css");
        for size in ["standard", "larger", "large"] {
            let block = if size == "standard" {
                css
            } else {
                css.split_once(&format!("[data-text-size='{size}']"))
                    .unwrap()
                    .1
                    .split('}')
                    .next()
                    .unwrap()
            };
            let f = TypeScale::for_setting(size);
            for (role, px) in [
                ("page", f.page),
                ("section", f.section),
                ("body", f.body),
                ("label", f.label),
                ("control", f.control),
                ("meta", f.meta),
                ("metric", f.metric),
                ("gauge", f.gauge),
                ("subtitle", f.subtitle),
            ] {
                assert!(
                    block.contains(&format!("--type-{role}: {}px;", f32::from(px))),
                    "{size} {role}"
                );
            }
        }
        assert_eq!(
            TypeScale::for_setting(""),
            TypeScale::for_setting("standard")
        );
    }
}
