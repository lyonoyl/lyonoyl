use super::*;

/// What the message was taken for a promise by, for a failure to name.
fn found_in(text: &str) -> Vec<&'static str> {
    phrases::promises_in(&own_words(text))
}

#[track_caller]
pub(super) fn hands_a_file_over(texts: &[&str]) {
    let missed: Vec<_> = texts
        .iter()
        .filter(|text| !mentions_attachment("", text))
        .collect();
    assert!(missed.is_empty(), "no file seen in {missed:#?}");
}

#[track_caller]
pub(super) fn hands_nothing_over(texts: &[&str]) {
    let asked: Vec<_> = texts
        .iter()
        .filter(|text| mentions_attachment("", text))
        .map(|text| (text, found_in(text)))
        .collect();
    assert!(asked.is_empty(), "a file seen in {asked:#?}");
}

#[test]
fn a_message_with_nothing_in_it_hands_nothing_over() {
    hands_nothing_over(&["", " ", "\n\n", "A", "附"]);
    assert!(!mentions_attachment("", ""));
}

#[test]
fn the_words_are_found_in_any_language_whatever_the_rest_is_written_in() {
    hands_a_file_over(&[
        "Hi Kappa,\n\nanbei die Rechnung für März.\n\nThanks,\nZeta",
        "Добрый день! 添付のファイルをご確認ください。",
    ]);
}

#[test]
fn a_quotation_speaks_of_the_files_of_whoever_is_quoted() {
    hands_nothing_over(&[
        "Thank you!\n\nOn Monday, Kappa Vandel wrote:\n> Please find attached the report.\n> Kappa",
        "Danke!\n>Anbei die Rechnung für März",
        "ok\n>> Voir pièce jointe\n> merci",
    ]);
}

#[test]
fn what_is_written_between_quoted_lines_is_the_writers_own() {
    hands_a_file_over(&[
        "> Could you send me the report?\nAnbei die Rechnung für März.\n> And the budget?\nTomorrow.",
        // Under a signature too, which ends where the quotation begins.
        "-- \nZeta Quorin\n\nOn Monday, Kappa Vandel wrote:\n> The report?\nAnbei der Bericht.\n> Thanks",
    ]);
}

#[test]
fn a_signature_says_the_same_of_every_message() {
    let notice = "Dieser Text und die beigefügten Dateien sind vertraulich.";

    hands_a_file_over(&[notice]);
    hands_nothing_over(&[
        &format!("Bis morgen!\n\n-- \n{notice}"),
        &format!("Bis morgen!\n\n--\nZeta Quorin\n{notice}\n\nAm Montag schrieb Kappa:\n> Hallo"),
    ]);
}

#[test]
fn two_dashes_in_a_line_of_words_begin_no_signature() {
    hands_a_file_over(&[
        "Here it is -- anbei der Bericht",
        "-- anbei der Bericht",
        "---\nAnbei der Bericht",
    ]);
}

#[test]
fn a_message_passed_on_is_not_the_writers_own() {
    let passed_on = "---------- Weitergeleitete Nachricht ----------\nVon: Kappa Vandel\n\n\
                     Anbei die Rechnung für März.";

    hands_nothing_over(&[&format!("Zur Kenntnis.\n\n{passed_on}")]);
    hands_a_file_over(&[&format!(
        "Zur Kenntnis, Bericht siehe Anhang.\n\n{passed_on}"
    )]);
}

#[test]
fn a_row_of_dashes_alone_passes_nothing_on() {
    hands_a_file_over(&[
        "Hallo\n----------\nAnbei die Rechnung für März.",
        // Nor do words with a row on one side of them alone.
        "----- Anbei die Rechnung für März.",
        "Anbei die Rechnung für März. -----",
    ]);
}

#[test]
fn a_subject_counts_when_it_is_the_writers_own() {
    assert!(mentions_attachment("Rechnung im Anhang", ""));
    assert!(mentions_attachment(
        "Rest: Rechnung im Anhang",
        "Hallo Kappa"
    ));
    // The composer writes these two before the subject of what is answered and passed on.
    for inherited in [
        "Re: Rechnung im Anhang",
        "Fwd: Rechnung im Anhang",
        "RE:Rechnung im Anhang",
    ] {
        assert!(!mentions_attachment(inherited, "Danke!"), "{inherited}");
    }
    // Shorter than either mark, and cut inside a letter by the length of one.
    for other in ["", "R", "Яя", "é: Danke"] {
        assert!(!mentions_attachment(other, "Danke!"), "{other}");
    }
}

#[test]
fn what_is_typed_for_the_same_is_the_same() {
    hands_a_file_over(&[
        // Capitals, and the four letters Turkish makes of one.
        "ANBEI DIE RECHNUNG",
        "İLİŞİKTE BULABİLİRSİNİZ",
        "DOSYAYI ATIYORUM",
        "Dosyayi atiyorum",
        // An apostrophe either way, and a space of any kind and number, a line's end too.
        "Raporu attach'ledim",
        "Raporu attach’ledim",
        "Le devis est en\u{a0}pièce   jointe",
        "Le devis est en pièce\njointe",
        // A line broken inside a sentence of a script with no spaces.
        "添付の資料を\nご確認ください",
        // Wide letters and marks, as Japanese keyboards type them.
        "添付のＰＤＦをご確認ください",
        "添付：会議の資料",
        "添付:会議の資料",
        // Characters that draw nothing inside a word.
        "प्रति संलग्\u{200d}न है",
        "Der Bericht ist bei\u{ad}gefügt",
        // Arabic with its vowels and without, and with either alef.
        "مُرفَق لكم التقرير",
        "ارفقت لكم التقرير",
        // Urdu typed with the letters of an Arabic keyboard.
        "رپورٹ منسلك هے",
        "رسید اٹيچ كر ديا هے",
        // Hindi with the dot under a letter and without.
        "भरा हुआ फ़ॉर्म भेज रहा हूँ",
        "भरा हुआ फॉर्म भेज रहा हूँ",
        // Russian ё, which most people type as е.
        "Посмотрите прикреплённый договор",
        "Посмотрите прикрепленный договор",
        // Two of one Thai vowel for the other it looks like.
        "เเนบไฟล์มาให้แล้วค่ะ",
    ]);
}

#[test]
fn a_word_is_found_whole() {
    hands_nothing_over(&[
        // Inside another word, and at the end of one.
        "Der Urbanbeirat tagt am Montag",
        "Die Objekte sind fertig",
        // Before a vowel written as a mark: अटैची is a suitcase.
        "वह अटैची लेकर आया",
    ]);
}

#[test]
fn words_may_stand_between_the_parts_of_a_phrase_within_one_clause() {
    hands_a_file_over(&[
        "Ich hänge dir den Vertrag an.",
        "Ich hänge dir den Vertrag.pdf an!",
        "ich häng dir die datei an\nlg",
        "Ich hänge den Vertrag an und melde mich morgen.",
    ]);
    hands_nothing_over(&[
        "Ich hänge den Mantel an den Haken.",
        "Ich hänge das Bild auf. Fang schon mal an.",
        "Ich hänge fest, fang schon mal an.",
        "Ich hänge die Lampe am Samstag auf",
        &format!("Ich hänge {}an.", "sehr ".repeat(60)),
    ]);
}

#[test]
fn the_mark_that_ends_a_clause_may_begin_the_next_part() {
    hands_nothing_over(&[
        "Hier ist der Bericht: https://example.com/bericht",
        "Hier ist der Bericht:\n\nhttps://example.com/bericht",
        "Hier ist der Bericht https://example.com/bericht",
    ]);
    hands_a_file_over(&[
        "Hier ist der Bericht. https://example.com/bericht",
        "Hier ist der Bericht: fertig, mehr auf https://example.com/bericht",
    ]);
}

#[test]
fn either_of_several_words_is_looked_for() {
    hands_a_file_over(&[
        "Heute schicke ich Ihnen den Vertrag.",
        "Dann sende ich dir gleich die Fotos!",
        // The last word of a compound is the thing itself, and the first is not.
        "Wie besprochen sende ich Ihnen den Mietvertrag",
    ]);
    hands_nothing_over(&[
        "Dann schicke ich dir die Rechnungsnummer",
        "Morgen schicke ich der Bank den Vertrag",
        "Dann rufe ich dir ein Taxi, die Fotos sind toll",
    ]);
}

#[test]
fn an_exception_silences_only_what_it_touches() {
    hands_nothing_over(&["Leider war an Ihrer Nachricht keine Datei angehängt."]);
    hands_a_file_over(&[
        "Leider war an Ihrer Nachricht keine Datei angehängt. Meine finden Sie im Anhang.",
    ]);
}

#[test]
fn the_beginning_of_a_very_long_message_is_looked_through() {
    let promise = "Rechnung anbei";
    let filling = |characters: usize| "é".repeat(characters);

    let last = filling(LOOKED_THROUGH - promise.len() - 1);
    hands_a_file_over(&[&format!("{last} {promise}")]);
    hands_nothing_over(&[&format!("{} {promise}", filling(LOOKED_THROUGH))]);
}
