//! What a person looks for, with the options of `찾기`: capital letters, whole words, several words, no spaces, and `?` and
//! `*` for other letters.

use super::search_query::find_matches_limited;

/// The options of a search. Without them, a search looks for the same letters, small or capital.
#[derive(Debug, Clone, Copy, Default, serde::Deserialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub struct SearchOptions {
    /// `대소문자 구별`: a capital letter is not equal to the small one.
    pub case_sensitive: bool,
    /// `온전한 낱말`: only a space or an end of the text comes directly before and after the place. A punctuation mark
    /// counts as a letter, as in Hancom's program.
    pub whole_word: bool,
    /// `여러 단어 찾기`: a comma or a semicolon divides the text into words, and each of them counts. A space beside the
    /// separator belongs to the word, as in Hancom's program.
    pub several_words: bool,
    /// `띄어쓰기 무시`: each space of the text to find can be missing in the document. Other spaces of the document count.
    pub ignore_spaces: bool,
    /// `아무개 문자`: `?` is one letter, and `*` is the rest of the word, or nothing.
    pub wildcards: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Part {
    Letter(char),
    /// This space, or nothing.
    Space(char),
    One,
    Many,
}

/// The text to find, ready for many paragraphs.
pub(crate) struct Pattern<'a> {
    query: &'a str,
    options: SearchOptions,
    /// The words with parts. If two of them have a place at the same letter, the first one counts. Empty if the letters
    /// alone decide.
    words: Vec<Vec<Part>>,
}

impl<'a> Pattern<'a> {
    pub(crate) fn new(query: &'a str, options: SearchOptions) -> Self {
        let literal = !(options.whole_word
            || options.several_words
            || options.ignore_spaces
            || options.wildcards);
        let words: Vec<&str> = if literal {
            Vec::new()
        } else if options.several_words {
            query.split([',', ';']).collect()
        } else {
            vec![query]
        };
        // A word of spaces alone is a space after the last separator. Nobody looks for all spaces with it.
        let words = (words.into_iter())
            .filter(|word| !(options.several_words && word.trim().is_empty()))
            .map(|word| parts_of(word, options))
            .filter(|parts| !parts.is_empty())
            .collect();
        Self {
            query,
            options,
            words,
        }
    }

    /// The letters without other options.
    pub(crate) fn letters(query: &'a str, case_sensitive: bool) -> Self {
        let options = SearchOptions {
            case_sensitive,
            ..Default::default()
        };
        Self::new(query, options)
    }

    fn is_literal(&self) -> bool {
        let options = self.options;
        !(options.whole_word || options.several_words || options.ignore_spaces || options.wildcards)
    }

    /// True if nothing can have this text.
    pub(crate) fn is_empty(&self) -> bool {
        if self.is_literal() {
            self.query.is_empty()
        } else {
            self.words.is_empty()
        }
    }

    /// The places (start and length, in letters) from the first one to the last one. They have no letter in common.
    pub(crate) fn places(&self, text: &str) -> Vec<(usize, usize)> {
        if self.is_literal() {
            return find_matches_limited(text, self.query, self.options.case_sensitive, usize::MAX);
        }
        if self.words.is_empty() || text.is_empty() {
            return Vec::new();
        }
        let original: Vec<char> = text.chars().collect();
        // A small letter can have more code points than the capital one. Each of them knows its letter.
        let letters: Vec<(char, usize)> = original
            .iter()
            .enumerate()
            .flat_map(|(index, &letter)| {
                folded(letter, self.options.case_sensitive).map(move |one| (one, index))
            })
            .collect();
        let mut places = Vec::new();
        let mut free = 0;
        for start in 0..letters.len() {
            let first = letters[start].1;
            if first < free || (start > 0 && letters[start - 1].1 == first) {
                continue;
            }
            if self.options.whole_word && first > 0 && !original[first - 1].is_whitespace() {
                continue;
            }
            // A word with `*` at its start begins at the start of the word in the text.
            let begins = first == free || original[first - 1].is_whitespace();
            let end = (self.words.iter())
                .filter(|word| begins || word[0] != Part::Many)
                .find_map(|word| self.end_of(word, &letters[start..], &original));
            if let Some(end) = end {
                places.push((first, end - first));
                free = end;
            }
        }
        places
    }

    /// The end of the longest place at the start of `letters`. All open positions in the word move together, so a text
    /// with many `*` takes no more time than one with few.
    fn end_of(&self, word: &[Part], letters: &[(char, usize)], original: &[char]) -> Option<usize> {
        let mut open = vec![false; word.len() + 1];
        open[0] = true;
        let mut end = None;
        skip_optional(word, &mut open);
        for (index, &(letter, place)) in letters.iter().enumerate() {
            let space = letter.is_whitespace();
            let mut next = vec![false; open.len()];
            for at in (0..word.len()).filter(|&at| open[at]) {
                match word[at] {
                    Part::Letter(wanted) | Part::Space(wanted) if wanted == letter => {
                        next[at + 1] = true
                    }
                    Part::One if !space => next[at + 1] = true,
                    Part::Many if !space => next[at] = true,
                    _ => {}
                }
            }
            skip_optional(word, &mut next);
            if !next.contains(&true) {
                break;
            }
            let last = letters.get(index + 1).is_none_or(|next| next.1 != place);
            let after = original.get(place + 1);
            let whole =
                !self.options.whole_word || after.is_none_or(|letter| letter.is_whitespace());
            if next[word.len()] && last && whole {
                end = Some(place + 1);
            }
            open = next;
        }
        end
    }
}

/// `*` and a space can also be nothing.
fn skip_optional(word: &[Part], open: &mut [bool]) {
    for at in 0..word.len() {
        if open[at] && matches!(word[at], Part::Many | Part::Space(_)) {
            open[at + 1] = true;
        }
    }
}

fn folded(letter: char, case_sensitive: bool) -> impl Iterator<Item = char> {
    let same = case_sensitive.then_some(letter);
    let small = (!case_sensitive).then(|| letter.to_lowercase());
    same.into_iter().chain(small.into_iter().flatten())
}

fn parts_of(word: &str, options: SearchOptions) -> Vec<Part> {
    let mut parts = Vec::new();
    for letter in word.chars() {
        match letter {
            '?' if options.wildcards => parts.push(Part::One),
            '*' if options.wildcards => {
                if parts.last() != Some(&Part::Many) {
                    parts.push(Part::Many);
                }
            }
            _ if options.ignore_spaces && letter.is_whitespace() => {
                parts.push(Part::Space(letter));
            }
            _ => parts.extend(folded(letter, options.case_sensitive).map(Part::Letter)),
        }
    }
    parts
}

#[cfg(test)]
mod tests {
    use super::{Pattern, SearchOptions};

    fn found(text: &str, query: &str, options: SearchOptions) -> Vec<String> {
        let letters: Vec<char> = text.chars().collect();
        Pattern::new(query, options)
            .places(text)
            .into_iter()
            .map(|(start, length)| letters[start..start + length].iter().collect())
            .collect()
    }

    /// The places of Hancom's program 12.30.0 in the same texts.
    #[test]
    fn a_whole_word_has_a_space_or_an_end_on_each_side() {
        let whole = SearchOptions {
            whole_word: true,
            ..Default::default()
        };
        let starts = |text: &str, query: &str| Pattern::new(query, whole).places(text);
        assert_eq!(starts("한글과 참한글 한글. 한글", "한글"), [(12, 2)]);
        assert_eq!(starts("Plan plans PLAN_2", "plan"), [(0, 4)]);
        let marks = "plan1 1plan (plan) plan-b plan. plan한 plan";
        assert_eq!(starts(marks, "plan"), [(38, 4)]);
    }

    #[test]
    fn several_words_count_together() {
        let several = SearchOptions {
            several_words: true,
            ..Default::default()
        };
        let text = "한글 문서와 컴퓨터, 컴퓨터";
        // The space after the separator belongs to the word.
        assert_eq!(
            found(text, "한글; 컴퓨터,", several),
            ["한글", " 컴퓨터", " 컴퓨터"]
        );
        // The first word of the list wins at one place.
        assert_eq!(found("보고서 보고", "보고,보고서", several), ["보고"; 2]);
        let order = ["보고서", "보고"];
        assert_eq!(found("보고서 보고", "보고서,보고", several), order);
        // A space after the last separator is no word.
        assert_eq!(found(text, "한글, ", several), ["한글"]);
        assert!(found(text, " ; ,", several).is_empty());
    }

    #[test]
    fn a_text_counts_also_without_its_spaces() {
        let spaces = SearchOptions {
            ignore_spaces: true,
            ..Default::default()
        };
        let text = "보통 명사, 보통명사, 보 통  명사, 보통  명사";
        let both = ["보통 명사", "보통명사"];
        assert_eq!(found(text, "보통 명사", spaces), both);
        assert_eq!(found(text, "보통명사", spaces), ["보통명사"]);
        let text = "가 나 다, 가나다, 가 나다, 가나 다";
        let all = ["가 나 다", "가나다", "가 나다", "가나 다"];
        assert_eq!(found(text, "가 나 다", spaces), all);
        assert_eq!(found("말 말말", " 말", spaces), ["말", " 말", "말"]);
    }

    #[test]
    fn a_question_mark_is_one_letter_and_a_star_the_rest_of_the_word() {
        let wild = SearchOptions {
            wildcards: true,
            ..Default::default()
        };
        let text = "한글 한 한아름 대한민국 한 국";
        assert_eq!(found(text, "한?", wild), ["한글", "한아", "한민"]);
        assert_eq!(
            found(text, "한*", wild),
            ["한글", "한", "한아름", "한민국", "한"]
        );
        assert_eq!(found(text, "한*국", wild), ["한민국"]);
        assert_eq!(found(text, "*국", wild), ["대한민국", "국"]);
        assert_eq!(found(text, "한?*", wild), ["한글", "한아름", "한민국"]);
        // A punctuation mark is a letter of the word.
        let marks = "한글, 한-국 (한강) 한. 한/한 한\"글\"";
        let all = ["한글,", "한-국", "한강)", "한.", "한/한", "한\"글\""];
        assert_eq!(found(marks, "한*", wild), all);
        // Many stars in a long word take no long time.
        let long = "가".repeat(20_000);
        assert!(found(&long, "*가*가*가*가*가*나", wild).is_empty());
    }

    #[test]
    fn the_options_work_together() {
        let with = |whole_word, several_words, ignore_spaces, wildcards| SearchOptions {
            whole_word,
            several_words,
            ignore_spaces,
            wildcards,
            ..Default::default()
        };
        let whole_wild = with(true, false, false, true);
        let text = "한글과 참한글 한글. 한글";
        assert_eq!(found(text, "*한글", whole_wild), ["참한글", "한글"]);
        let text = "대한민국 한글 한 한글.";
        assert_eq!(found(text, "한*", whole_wild), ["한글", "한", "한글."]);
        let whole_spaces = with(true, false, true, false);
        let text = "옛 말 옛말 옛 말과";
        assert_eq!(found(text, "옛 말", whole_spaces), ["옛 말", "옛말"]);
        let text = "보고서 보고 계획 보고,계획";
        let whole_several = with(true, true, false, false);
        assert_eq!(found(text, "보고;계획", whole_several), ["보고", "계획"]);
        let several_spaces = with(false, true, true, false);
        let text = "보 고서 보고서 계획";
        let all = ["보 고", "보고", "계획"];
        assert_eq!(found(text, "보 고;계획", several_spaces), all);
    }

    #[test]
    fn a_letter_with_a_longer_small_form_keeps_its_place() {
        let whole = SearchOptions {
            whole_word: true,
            ..Default::default()
        };
        assert_eq!(found("İstanbul plan", "PLAN", whole), ["plan"]);
    }
}
