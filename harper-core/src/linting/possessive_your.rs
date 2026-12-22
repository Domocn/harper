use crate::{
    CharStringExt, Token, TokenKind,
    expr::{Expr, SequenceExpr},
    linting::{
        ExprLinter, Lint, LintKind, Suggestion,
        expr_linter::{Chunk, preceded_by_word},
    },
};

pub struct PossessiveYour {
    expr: SequenceExpr,
}

impl Default for PossessiveYour {
    fn default() -> Self {
        // A noun that is also a verb (help) is checked further below.
        let pattern = SequenceExpr::aco("you")
            .then_whitespace()
            .then_kind_except(TokenKind::is_nominal, &["guys", "what's"]);

        Self { expr: pattern }
    }
}

impl ExprLinter for PossessiveYour {
    type Unit = Chunk;

    fn expr(&self) -> &dyn Expr {
        &self.expr
    }

    fn match_to_lint_with_context(
        &self,
        matched_tokens: &[Token],
        source: &[char],
        ctx: Option<(&[Token], &[Token])>,
    ) -> Option<Lint> {
        if preceded_by_word(ctx, |pw| pw.kind.is_verb()) {
            return None;
        }

        // A noun that is also a verb only after for, with or about, as the last word of the clause,
        // and not a time or someone spoken to: "Thank you for you help." (not "for you today").
        let noun = matched_tokens.last()?;
        let homograph = noun.kind.is_likely_homograph();
        if homograph
            && (!preceded_by_word(ctx, |pw| {
                pw.get_ch(source)
                    .eq_any_ignore_ascii_case_str(&["for", "with", "about"])
            }) || !noun.kind.is_singular_nominal()
                || noun.kind.is_pronoun()
                || matches!(ctx, Some((_, [next, ..])) if next.kind.is_whitespace())
                || noun.get_ch(source).eq_any_ignore_ascii_case_str(&[
                    "again",
                    "babe",
                    "bro",
                    "buddy",
                    "darling",
                    "dear",
                    "dude",
                    "here",
                    "hun",
                    "lad",
                    "love",
                    "man",
                    "mate",
                    "now",
                    "pal",
                    "sir",
                    "son",
                    "sweetheart",
                    "there",
                    "today",
                    "tomorrow",
                    "tonight",
                    "yesterday",
                ]))
        {
            return None;
        }

        let span = matched_tokens.first()?.span;
        let orig_chars = span.get_content(source);

        Some(Lint {
            span,
            lint_kind: LintKind::WordChoice,
            suggestions: ["your", "you're a", "you're an"]
                .iter()
                .take(if homograph { 1 } else { 3 })
                .map(|s| Suggestion::replace_with_match_case(s.chars().collect(), orig_chars))
                .collect(),
            message: "The possessive version of this word is more common in this context."
                .to_owned(),
            ..Default::default()
        })
    }

    fn description(&self) -> &'static str {
        "The possessive form of `you` is more likely before nouns."
    }
}

#[cfg(test)]
mod tests {
    use crate::linting::tests::{assert_lint_count, assert_no_lints, assert_suggestion_result};

    use super::PossessiveYour;

    #[test]
    #[ignore = "currently fails because comments is a homographs (verb or noun)"]
    fn your_comments() {
        assert_suggestion_result(
            "You comments may end up in the documentation.",
            PossessiveYour::default(),
            "Your comments may end up in the documentation.",
        );
    }

    #[test]
    fn allow_intro_page() {
        assert_lint_count(
            "You can try out an editor that uses Harper under-the-hood here.",
            PossessiveYour::default(),
            0,
        );
    }

    #[test]
    fn allow_you_guys() {
        assert_lint_count(
            "I mean I'm pretty sure you guys can't do anything with this stuff.",
            PossessiveYour::default(),
            0,
        );
    }

    #[test]
    fn test_suggestion_your() {
        assert_suggestion_result(
            "You combination of artist and teacher.",
            PossessiveYour::default(),
            "Your combination of artist and teacher.",
        );
    }

    #[test]
    fn test_suggestion_youre_a() {
        assert_suggestion_result(
            "You combination of artist and teacher.",
            PossessiveYour::default(),
            "You're a combination of artist and teacher.",
        );
    }

    #[test]
    #[ignore]
    fn test_suggestion_multiple() {
        assert_suggestion_result(
            "You knowledge. You imagination. You icosahedron",
            PossessiveYour::default(),
            "Your knowledge. Your imagination. You're an icosahedron",
        );
    }

    #[test]
    fn dont_flag_just_showing_you() {
        assert_lint_count(
            "I'm just showing you what's available and how to use it.",
            PossessiveYour::default(),
            0,
        );
    }

    #[test]
    fn allows_issue_1583() {
        assert_no_lints(
            "Note that in a world with modules everywhere, you almost never need an IIFE",
            PossessiveYour::default(),
        );
    }

    #[test]
    fn dont_flag_1919_brought_you() {
        assert_lint_count(
            "team who also brought you [BloodHound Enterprise](http://specterops.io/bloodhound-verview/).",
            PossessiveYour::default(),
            0,
        );
    }

    #[test]
    fn dont_flag_1919_teaches_you() {
        assert_lint_count(
            "Teaches you PyTorch and many machine learning concepts in a hands-on, code-first way.",
            PossessiveYour::default(),
            0,
        );
    }

    #[test]
    fn corrects_for_you_help() {
        assert_suggestion_result(
            "Thank you for you help.",
            PossessiveYour::default(),
            "Thank you for your help.",
        );
        assert_suggestion_result(
            "Thanks again for you support, it means a lot.",
            PossessiveYour::default(),
            "Thanks again for your support, it means a lot.",
        );
    }

    #[test]
    fn allows_for_you_before_more_words() {
        assert_no_lints("I made a cake for you guys.", PossessiveYour::default());
        assert_no_lints("We can do this for you today.", PossessiveYour::default());
        assert_no_lints("This is for you mate.", PossessiveYour::default());
        assert_no_lints(
            "Is there anything I can help with for you?",
            PossessiveYour::default(),
        );
    }
}
