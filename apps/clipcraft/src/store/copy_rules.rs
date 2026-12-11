//! The rules a new copy is checked against: ignored text patterns, the sensitive-text rules, and
//! the apps excluded from the history.

use super::{AppRef, Sensitive, Store, detect_sensitive};

impl Store {
    /// Does the text match a "Don't save" rule (#367, once "Don't save text like this")? The same
    /// matcher as the other text rules, asked about the whole text, as before. Not tied to
    /// "Spot sensitive text automatically": that switch is for the Sensitive rules only.
    pub fn ignored_by_pattern(&mut self, text: &str) -> bool {
        self.rules().dont_save(text)
    }

    /// The sensitive-text rules in force, compiled once for as long as the list stays as it is.
    pub(crate) fn rules(&mut self) -> std::sync::Arc<crate::rules::RuleSet> {
        let key = serde_json::to_string(&self.settings.sensitive_rules).unwrap_or_default();
        match &self.rules_cache {
            Some((k, set)) if *k == key => set.clone(),
            _ => {
                let set = std::sync::Arc::new(crate::rules::RuleSet::new(&self.settings));
                self.rules_cache = Some((key, set.clone()));
                set
            }
        }
    }

    /// What makes a copy of `text` sensitive, if anything (#360): the built-in checks the list
    /// leaves on, then the rules whose action is Sensitive (decision D2). Nothing at all while
    /// "Spot sensitive text automatically" is off. A rule whose action is "AI only" never
    /// shows here: it only keeps a text from AI tools.
    pub(crate) fn sensitive_for(&mut self, text: &str) -> Option<Sensitive> {
        if !self.settings.detect_sensitive {
            return None;
        }
        let rules = self.rules();
        detect_sensitive(text)
            .filter(|found| rules.builtin_allows(*found))
            .or_else(|| rules.for_copy(text).map(Sensitive::Rule))
    }

    pub fn note_recent_app(&mut self, app: &AppRef) {
        if self.recent_apps.first().is_some_and(|a| a == app) {
            return;
        }
        self.recent_apps.retain(|a| a != app);
        self.recent_apps.insert(0, app.clone());
        self.recent_apps.truncate(15);
    }

    /// Should a copy be ignored because of the Exclude list? Checks the app in front now, the
    /// one in front just before (in case you switched right after copying), and the clipboard's
    /// data types (some apps copy without coming to the front). Returns the matching app name.
    pub fn excluded_copy(
        &self,
        front: Option<&AppRef>,
        before: Option<&AppRef>,
        types: &[String],
    ) -> Option<String> {
        let list = &self.settings.excluded_apps;
        let by_app = |a: Option<&AppRef>| a.and_then(|a| list.iter().find(|e| e.matches(a)));
        let by_type = list.iter().find(|e| types.iter().any(|t| e.owns_type(t)));
        let listed = by_app(front).or(by_app(before)).or(by_type);
        if self.settings.exclude_all_except {
            // Allow-list: ignore unless the copy comes from a listed app.
            match listed {
                Some(_) => None,
                None => Some(
                    front
                        .map(|a| a.name.clone())
                        .unwrap_or_else(|| "another app".into()),
                ),
            }
        } else {
            listed.map(|e| e.name.clone())
        }
    }

    #[cfg(test)]
    pub fn is_excluded(&self, app: &AppRef) -> bool {
        let listed = self.settings.excluded_apps.iter().any(|a| a.matches(app));
        // "Ignore all apps except the listed ones" turns the list into an allow-list.
        if self.settings.exclude_all_except {
            !listed
        } else {
            listed
        }
    }
}
