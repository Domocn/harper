use crate::expr::{All, Expr, SequenceExpr, SpelledNumberExpr};
use crate::linting::expr_linter::Chunk;
use crate::linting::{ExprLinter, LintKind, Suggestion};
use crate::patterns::{NominalPhrase, WordSet};
use crate::token_string_ext::TokenStringExt;
use crate::{CharStringExt, Lint, Token};

pub struct QuantifierNumeralConflict {
    expr: All,
}

impl Default for QuantifierNumeralConflict {
    fn default() -> Self {
        Self {
            expr: All::new(vec![
                Box::new(
                    SequenceExpr::default()
                        .then_quantifier()
                        .t_ws()
                        .then_longest_of([
                            Box::new(SpelledNumberExpr) as Box<dyn Expr>,
                            Box::new(SequenceExpr::default().then_cardinal_number()),
                        ]),
                ),
                Box::new(SequenceExpr::unless(SequenceExpr::any_of([
                    Box::new(WordSet::new(["all", "any", "every", "no"])) as Box<dyn Expr>,
                    Box::new(SequenceExpr::word_set(["each", "some"]).t_ws().t_aco("one")),
                ]))),
            ]),
        }
    }
}

impl ExprLinter for QuantifierNumeralConflict {
    type Unit = Chunk;

    fn expr(&self) -> &dyn Expr {
        &self.expr
    }

    fn match_to_lint_with_context(
        &self,
        toks: &[Token],
        src: &[char],
        ctx: Option<(&[Token], &[Token])>,
    ) -> Option<Lint> {
        // If there's a hyphen straight after the number it's probably part of a compound
        if let Some((_, [next_tok, ..])) = ctx
            && next_tok.kind.is_hyphen()
        {
            return None;
        }

        // A plain four-digit number in a plausible year range that is followed by another word
        // is probably a year used as a label, as in "both 1979 entries" or "most 2020 graduates".
        if let Some((_, [ws, next_word, ..])) = ctx
            && ws.kind.is_whitespace()
            && next_word.kind.is_word()
            && is_plausible_year(toks.last()?.get_str(src).as_str())
        {
            return None;
        }

        let qtok = toks.first().unwrap();
        let quant = qtok.get_str(src);

        // Handle special cases for "least", "most", "each", and "both"
        match quant.to_ascii_lowercase().as_str() {
            "least" | "most" => {
                if let Some((previous, _)) = ctx
                    && let [.., prev_word, prev_space] = previous
                    && prev_space.kind.is_whitespace()
                    && prev_word.kind.is_word()
                    && prev_word.get_ch(src).eq_ch(&['a', 't'])
                {
                    return None;
                }
            }

            "each" => {
                return Some(Lint {
                    span: qtok.span,
                    lint_kind: LintKind::Usage,
                    suggestions: vec![Suggestion::replace_with_match_case(
                        "every".chars().collect(),
                        qtok.get_ch(src),
                    )],
                    message: "Use 'every' instead of 'each' before a number.".to_owned(),
                    ..Default::default()
                });
            }

            "both" => {
                if let Some((_, following)) = ctx
                    && let Some(noun_phrase_span) = NominalPhrase.run(1, following, src)
                    && let [ws, conj, ..] = following.get(noun_phrase_span.end..).unwrap_or(&[])
                    && ws.kind.is_whitespace()
                    && conj.kind.is_conjunction()
                    && conj.get_str(src).eq_ignore_ascii_case("and")
                {
                    return None;
                }
            }

            _ => {} // Continue with the default case
        }

        Some(Lint {
            span: toks.span()?,
            lint_kind: LintKind::Grammar,
            suggestions: vec![],
            message: format!("The word '{quant}' should not be used before a number."),
            ..Default::default()
        })
    }

    fn description(&self) -> &'static str {
        "Detects quantifier-numeral conflicts."
    }
}

/// Whether `num` is written like a year: four plain digits from 1800 to 2100.
fn is_plausible_year(num: &str) -> bool {
    num.len() == 4
        && num.bytes().all(|b| b.is_ascii_digit())
        && num.parse::<u16>().is_ok_and(|n| (1800..=2100).contains(&n))
}

#[cfg(test)]
mod tests {
    use crate::linting::tests::{assert_lint_count, assert_no_lints, assert_suggestion_result};

    use super::QuantifierNumeralConflict;

    #[test]
    fn flag_several_two() {
        assert_lint_count(
            "A few minutes ago, there was an outage due to several two hosts being down at the same time.",
            QuantifierNumeralConflict::default(),
            1,
        );
    }

    #[test]
    fn dont_flag_at_least() {
        assert_no_lints(
            "Serving a company that encourages the \"996\" work schedule usually means working for at least 60 hours per week.",
            QuantifierNumeralConflict::default(),
        );
    }

    #[test]
    fn dont_flag_at_most() {
        assert_no_lints(
            "But don't worry, the second machine takes at most 3 years.",
            QuantifierNumeralConflict::default(),
        );
    }

    #[test]
    fn dont_flag_both_32_bit_and_64_bit() {
        assert_no_lints(
            "Both 32 bit and 64 bit architectures are supported.",
            QuantifierNumeralConflict::default(),
        );
    }

    #[test]
    fn dont_flag_more_1_click() {
        assert_no_lints(
            "For more 1-click cloud deployments, see [Cloud Deployment",
            QuantifierNumeralConflict::default(),
        );
    }

    #[test]
    fn correct_each_2() {
        assert_suggestion_result(
            "OSSEC by default run rootkit check each 2 hours.",
            QuantifierNumeralConflict::default(),
            "OSSEC by default run rootkit check every 2 hours.",
        );
    }

    #[test]
    fn ignore_no_two_adjacent_characters_2486() {
        assert_no_lints(
            "No two adjacent characters are the same.",
            QuantifierNumeralConflict::default(),
        );
    }

    #[test]
    fn dont_flag_both_1979_entries_5216() {
        assert_no_lints(
            "If you choose both 1979 entries, you get two.",
            QuantifierNumeralConflict::default(),
        );
    }

    #[test]
    fn dont_flag_several_2024_models() {
        assert_no_lints(
            "We compared several 2024 models.",
            QuantifierNumeralConflict::default(),
        );
    }

    #[test]
    fn dont_flag_most_2020_graduates() {
        assert_no_lints(
            "Most 2020 graduates found work.",
            QuantifierNumeralConflict::default(),
        );
    }

    #[test]
    fn dont_flag_several_2019_vintages() {
        assert_no_lints(
            "He bought several 2019 vintages.",
            QuantifierNumeralConflict::default(),
        );
    }

    #[test]
    fn dont_flag_some_2024_data() {
        assert_no_lints(
            "Some 2024 data was lost.",
            QuantifierNumeralConflict::default(),
        );
    }

    #[test]
    fn dont_flag_both_2023_and_2024() {
        assert_no_lints(
            "Both 2023 and 2024 were good years.",
            QuantifierNumeralConflict::default(),
        );
    }

    #[test]
    fn dont_flag_both_1979_and_1980() {
        assert_no_lints(
            "Both 1979 and 1980 are listed.",
            QuantifierNumeralConflict::default(),
        );
    }

    #[test]
    fn dont_flag_each_2025_model() {
        assert_no_lints(
            "Each 2025 model ships with a charger.",
            QuantifierNumeralConflict::default(),
        );
    }

    #[test]
    fn flag_several_3000_hosts() {
        assert_lint_count(
            "There were several 3000 hosts down.",
            QuantifierNumeralConflict::default(),
            1,
        );
    }

    #[test]
    fn flag_several_10000_hosts() {
        assert_lint_count(
            "There were several 10000 hosts down.",
            QuantifierNumeralConflict::default(),
            1,
        );
    }

    #[test]
    fn flag_several_2200_tickets() {
        assert_lint_count(
            "Several 2200 tickets were sold.",
            QuantifierNumeralConflict::default(),
            1,
        );
    }

    #[test]
    fn flag_several_1500_people() {
        assert_lint_count(
            "There were several 1500 people there.",
            QuantifierNumeralConflict::default(),
            1,
        );
    }

    #[test]
    fn flag_several_2199_tickets() {
        assert_lint_count(
            "Several 2199 tickets were sold.",
            QuantifierNumeralConflict::default(),
            1,
        );
    }

    #[test]
    fn flag_several_year_like_number_at_end() {
        assert_lint_count(
            "We need several 2000.",
            QuantifierNumeralConflict::default(),
            1,
        );
    }

    #[test]
    fn correct_each_1000_users() {
        assert_suggestion_result(
            "Each 1000 users adds a server.",
            QuantifierNumeralConflict::default(),
            "Every 1000 users adds a server.",
        );
    }

    #[test]
    #[ignore = "a count from 1800 to 2100 before a noun reads like a year"]
    fn flag_several_2000_hosts() {
        assert_lint_count(
            "There were several 2000 hosts down.",
            QuantifierNumeralConflict::default(),
            1,
        );
    }
}
