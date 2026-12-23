//! Two-tier Thai-script bleed repair for Khmer-dominant transcripts.
//!
//! Tier 1 applies an exact, longest-match semantic map for spoken Khmer words
//! that ASR backends frequently emit as translated Thai words.
//! Tier 2 applies an Old-Khmer / Brahmi Unicode cognate mapping strictly for
//! unmapped Thai fragments embedded directly inside a Khmer word (for example
//! `បរិยากาศ` -> `បរិយាកាស`). Standalone unmapped Thai runs are left untouched
//! and counted in `residual_thai_chars` so callers can log privacy-safe counts
//! without inventing guessed Khmer text.

/// Privacy-safe summary of a Thai-bleed repair pass (counts only, never text).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ThaiBleedReport {
    pub(crate) text: String,
    pub(crate) repaired_runs: usize,
    pub(crate) cognate_chars_mapped: usize,
    pub(crate) residual_thai_chars: usize,
}

/// High-precision Thai-to-Khmer semantic bleed dictionary.
/// Ordered matching picks the longest prefix at each step.
pub(crate) const THAI_BLEED_MAP: &[(&str, &str)] = &[
    // Existing baseline entries (preserved verbatim).
    ("บรรยากาศ", "បរិយាកាស"),
    ("เนื่องจาก", "ដោយសារតែ"),
    ("เท่าไหร่", "ប៉ុន្មាន"),
    ("พรุ่งนี้", "ថ្ងៃស្អែក"),
    ("เมื่อวาน", "ម្សិលមិញ"),
    ("เพราะว่า", "ព្រោះថា"),
    ("อย่างไร", "យ៉ាងណា"),
    ("ขอบคุณ", "អរគុណ"),
    ("สวัสดี", "សួស្ដី"),
    ("ขอโทษ", "សុំទោស"),
    ("สำหรับ", "សម្រាប់"),
    ("ต้องการ", "ត្រូវការ"),
    ("สามารถ", "អាច"),
    ("ทำงาน", "ធ្វើការ"),
    ("ตอนนี้", "ឥឡូវនេះ"),
    ("วันนี้", "ថ្ងៃនេះ"),
    ("อากาศ", "អាកាស"),
    ("ยากาศ", "យាកាស"),
    ("ปัญหา", "បញ្ហា"),
    ("ไม่ได้", "មិនបាន"),
    ("แล้วก็", "ហើយក៏"),
    ("เพราะ", "ព្រោះ"),
    ("ด้วย", "ផងដែរ"),
    ("เวลา", "ពេលវេលា"),
    ("ช่วย", "ជួយ"),
    ("จริง", "ពិត"),
    ("ต้อง", "ត្រូវ"),
    ("แล้ว", "ហើយ"),
    ("ของ", "របស់"),
    ("หรือ", "ឬ"),
    ("แต่", "ប៉ុន្តែ"),
    ("และ", "និង"),
    ("กับ", "ជាមួយ"),
    ("เป็น", "ជា"),
    ("มาก", "ណាស់"),
    ("จาก", "ពី"),
    ("อยู่", "នៅ"),
    ("ครับ", "បាទ"),
    ("ค่ะ", "ចាស"),
    ("ที่", "ដែល"),
    ("ใน", "ក្នុង"),
    ("ได้", "បាន"),
    ("ไม่", "មិន"),
    ("นี้", "នេះ"),
    ("นั้น", "នោះ"),
    ("ถ้า", "បើ"),
    ("ก็", "ក៏"),
    ("จะ", "នឹង"),
    ("มี", "មាន"),
    ("ให้", "ឱ្យ"),
    ("ไป", "ទៅ"),
    ("มา", "មក"),
    ("ทำ", "ធ្វើ"),
    ("ใช่", "មែន"),
    ("ดี", "ល្អ"),
    ("คน", "មនុស្ស"),
    ("งาน", "ការងារ"),
    ("เรา", "យើង"),
    ("คุณ", "អ្នក"),
    ("เขา", "គាត់"),
    // Expanded high-frequency spoken Khmer-to-Thai bleed entries.
    ("ไม่เป็นไร", "មិនអីទេ"),
    ("หรือเปล่า", "ឬអត់"),
    ("เหมือนกัน", "ដូចគ្នា"),
    ("เข้าใจ", "យល់"),
    ("เมื่อไหร่", "ពេលណា"),
    ("ที่ไหน", "នៅឯណា"),
    ("ทั้งหมด", "ទាំងអស់"),
    ("เท่านั้น", "ប៉ុណ្ណោះ"),
    ("ด้วยกัน", "ជាមួយគ្នា"),
    ("อีกแล้ว", "ម្ដងទៀត"),
    ("ตอนเช้า", "ពេលព្រឹក"),
    ("ตอนบ่าย", "ពេលរសៀល"),
    ("ตอนเย็น", "ពេលល្ងាច"),
    ("กลางคืน", "ពេលយប់"),
    ("ชั่วโมง", "ម៉ោង"),
    ("สำคัญ", "សំខាន់"),
    ("ข้อความ", "សារ"),
    ("หน้าจอ", "អេក្រង់"),
    ("ข้อมูล", "ទិន្នន័យ"),
    ("อาจจะ", "ប្រហែលជា"),
    ("ถ้าหาก", "ប្រសិនបើ"),
    ("ทำไม", "ហេតុអ្វី"),
    ("อะไร", "អ្វី"),
    ("กำลัง", "កំពុង"),
    ("เหมือน", "ដូច"),
    ("อาทิตย์", "សប្ដាហ៍"),
    ("เดือน", "ខែ"),
    ("นาที", "នាទី"),
    ("ระบบ", "ប្រព័ន្ធ"),
    ("เสร็จ", "រួចរាល់"),
    ("เริ่ม", "ចាប់ផ្ដើម"),
    ("หยุด", "ឈប់"),
    ("เขียน", "សរសេរ"),
    ("เรียน", "រៀន"),
    ("หน่อย", "បន្តិច"),
    ("เรื่อง", "រឿង"),
    ("เพื่อ", "ដើម្បី"),
    ("ก่อน", "មុន"),
    ("หลัง", "ក្រោយ"),
    ("อยาก", "ចង់"),
    ("ควร", "គួរ"),
    ("เปิด", "បើក"),
    ("ปิด", "បិទ"),
    ("ส่ง", "ផ្ញើ"),
    ("รับ", "ទទួល"),
    ("ฟัง", "ស្ដាប់"),
    ("พูด", "និយាយ"),
    ("อ่าน", "អាន"),
    ("คิด", "គិត"),
    ("รู้", "ដឹង"),
    ("เชื่อ", "ជឿ"),
    ("รอ", "រង់ចាំ"),
    ("เร็ว", "លឿន"),
    ("ช้า", "យឺត"),
    ("ใหม่", "ថ្មី"),
    ("เก่า", "ចាស់"),
    ("ใหญ่", "ធំ"),
    ("เล็ก", "តូច"),
    ("เยอะ", "ច្រើន"),
    ("น้อย", "តិច"),
    ("ง่าย", "ងាយ"),
    ("ยาก", "ពិបាក"),
    ("กว่า", "ជាង"),
    ("ถึง", "ដល់"),
    ("นอก", "ក្រៅ"),
    ("บน", "លើ"),
    ("ล่าง", "ក្រោម"),
    ("ปี", "ឆ្នាំ"),
    ("ดู", "មើល"),
    ("ๆ", "ៗ"),
];

pub(crate) fn is_khmer(ch: char) -> bool {
    matches!(ch, '\u{1780}'..='\u{17FF}')
}

pub(crate) fn is_khmer_word_char(ch: char) -> bool {
    matches!(ch, '\u{1780}'..='\u{17D3}' | '\u{17DD}')
}

pub(crate) fn is_khmer_word_or_digit(ch: char) -> bool {
    is_khmer_word_char(ch) || matches!(ch, '\u{17E0}'..='\u{17E9}')
}

pub(crate) fn is_thai(ch: char) -> bool {
    matches!(ch, '\u{0E00}'..='\u{0E7F}')
}

/// Old-Khmer / Brahmi Unicode cognate mapping for Thai characters that appear
/// directly adjacent to Khmer letters inside the same word (mid-word script
/// slip). Ambiguous Thai tone marks (`่ ้ ๊ ๋`) intentionally return `None`.
fn thai_to_khmer_cognate(ch: char) -> Option<&'static str> {
    Some(match ch {
        'ก' => "ក",
        'ข' => "ខ",
        'ค' => "គ",
        'ฆ' => "ឃ",
        'ง' => "ង",
        'จ' => "ច",
        'ฉ' => "ឆ",
        'ช' => "ជ",
        'ซ' => "ស",
        'ฌ' => "ឈ",
        'ญ' => "ញ",
        'ฎ' | 'ด' => "ដ",
        'ฏ' | 'ต' => "ត",
        'ฐ' => "ឋ",
        'ฑ' => "ឌ",
        'ฒ' => "ឍ",
        'ณ' => "ណ",
        'ถ' => "ថ",
        'ท' => "ទ",
        'ธ' => "ធ",
        'น' => "ន",
        'บ' | 'ป' => "ប",
        'ผ' => "ផ",
        'พ' => "ព",
        'ฝ' | 'ฟ' => "ហ្វ",
        'ภ' => "ភ",
        'ม' => "ម",
        'ย' => "យ",
        'ร' => "រ",
        'ล' => "ល",
        'ว' => "វ",
        'ศ' | 'ษ' | 'ส' => "ស",
        'ห' | 'ฮ' => "ហ",
        'ฬ' => "ឡ",
        'อ' => "អ",
        'า' => "ា",
        'ิ' => "ិ",
        'ี' => "ី",
        'ึ' => "ឹ",
        'ื' => "ឺ",
        'ุ' => "ុ",
        'ู' => "ូ",
        'เ' => "េ",
        'แ' => "ែ",
        'โ' => "ោ",
        'ไ' | 'ใ' => "ៃ",
        'ะ' => "ៈ",
        'ๆ' => "ៗ",
        '๐' => "០",
        '๑' => "១",
        '๒' => "២",
        '๓' => "៣",
        '๔' => "៤",
        '๕' => "៥",
        '๖' => "៦",
        '๗' => "៧",
        '๘' => "៨",
        '๙' => "៩",
        _ => return None,
    })
}

fn repair_thai_run(
    mut run: &str,
    embedded_in_khmer: bool,
    out: &mut String,
    report: &mut ThaiBleedReport,
) {
    let mut mapped_any = false;
    while !run.is_empty() {
        if let Some(&(thai, khmer)) = THAI_BLEED_MAP
            .iter()
            .filter(|&&(thai, _)| run.starts_with(thai))
            .max_by_key(|&&(thai, _)| thai.len())
        {
            out.push_str(khmer);
            run = &run[thai.len()..];
            mapped_any = true;
        } else {
            let ch = run.chars().next().unwrap();
            if embedded_in_khmer && let Some(cognate) = thai_to_khmer_cognate(ch) {
                out.push_str(cognate);
                report.cognate_chars_mapped += 1;
                mapped_any = true;
            } else {
                out.push(ch);
                report.residual_thai_chars += 1;
            }
            run = &run[ch.len_utf8()..];
        }
    }
    if mapped_any {
        report.repaired_runs += 1;
    }
}

/// Repairs Thai bleed inside text that contains Khmer script.
/// - Pure Thai (`khmer_chars == 0`) is always returned untouched.
/// - Khmer-dominant text (`khmer_chars >= thai_chars`) repairs Tier 1 exact
///   words and Tier 2 embedded Brahmi cognates, reporting any unmapped Thai.
/// - Thai-dominant text containing a Khmer word is only repaired if every
///   Thai run resolves cleanly via Tier 1 (`residual_thai_chars == 0`);
///   otherwise the original text is preserved verbatim.
pub(crate) fn repair(text: &str) -> ThaiBleedReport {
    let mut khmer_chars = 0usize;
    let mut thai_chars = 0usize;
    for ch in text.chars() {
        if is_khmer(ch) {
            khmer_chars += 1;
        } else if is_thai(ch) {
            thai_chars += 1;
        }
    }
    if khmer_chars == 0 || thai_chars == 0 {
        return ThaiBleedReport {
            text: text.to_owned(),
            repaired_runs: 0,
            cognate_chars_mapped: 0,
            residual_thai_chars: thai_chars,
        };
    }

    let khmer_dominant = khmer_chars >= thai_chars;
    let mut report = ThaiBleedReport {
        text: String::with_capacity(text.len()),
        repaired_runs: 0,
        cognate_chars_mapped: 0,
        residual_thai_chars: 0,
    };
    let mut rest = text;
    let mut prev_char: Option<char> = None;
    while !rest.is_empty() {
        if let Some(pos) = rest.find(is_thai) {
            let prefix = &rest[..pos];
            if !prefix.is_empty() {
                report.text.push_str(prefix);
                prev_char = prefix.chars().next_back();
            }
            let thai_start = &rest[pos..];
            let thai_len = thai_start
                .char_indices()
                .find(|&(_, ch)| !is_thai(ch))
                .map_or(thai_start.len(), |(idx, _)| idx);
            let next_char = thai_start[thai_len..].chars().next();
            let embedded = khmer_dominant
                && (prev_char.is_some_and(is_khmer_word_or_digit)
                    || next_char.is_some_and(is_khmer_word_or_digit));
            let mut out = std::mem::take(&mut report.text);
            repair_thai_run(&thai_start[..thai_len], embedded, &mut out, &mut report);
            report.text = out;
            prev_char = thai_start[..thai_len].chars().next_back();
            rest = &thai_start[thai_len..];
        } else {
            report.text.push_str(rest);
            break;
        }
    }
    if !khmer_dominant && report.residual_thai_chars > 0 {
        return ThaiBleedReport {
            text: text.to_owned(),
            repaired_runs: 0,
            cognate_chars_mapped: 0,
            residual_thai_chars: thai_chars,
        };
    }
    report
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn protects_pure_and_thai_dominant_text() {
        let pure = "pure thai ของสำหรับแล้ว";
        let r1 = repair(pure);
        assert_eq!(r1.text, pure);
        assert_eq!(r1.repaired_runs, 0);

        let thai_dominant = "วันนี้ผมอยากไปทำงานกับเพื่อนๆที่ออฟฟิศ ខ្មែរ";
        let r2 = repair(thai_dominant);
        assert_eq!(r2.text, thai_dominant);
        assert_eq!(r2.repaired_runs, 0);
    }

    #[test]
    fn repairs_exact_semantic_and_expanded_words() {
        let r = repair("ខ្ញុំ กำลัง รอ ข้อความ สำหรับ ตอนเย็น ด้วยกัน");
        assert_eq!(r.text, "ខ្ញុំ កំពុង រង់ចាំ សារ សម្រាប់ ពេលល្ងាច ជាមួយគ្នា");
        assert!(r.repaired_runs >= 6);
        assert_eq!(r.residual_thai_chars, 0);
    }

    #[test]
    fn repairs_embedded_mid_word_thai_via_brahmi_cognates() {
        // `ต` -> `ត`, `ร` -> `រ`, `า` -> `ា` when embedded inside a Khmer word.
        let r = repair("សួស្ដីបង នេះជាត្រาសម្គាល់");
        assert_eq!(r.text, "សួស្ដីបង នេះជាត្រាសម្គាល់");
        assert_eq!(r.cognate_chars_mapped, 1);
        assert_eq!(r.residual_thai_chars, 0);
    }

    #[test]
    fn keeps_unmapped_standalone_thai_and_reports_residual_count() {
        let r = repair("សួស្ដីបង ថ្ងៃនេះខ្ញុំញ៉ាំ ส้มตำ ឆ្ងាញ់ណាស់");
        assert_eq!(r.text, "សួស្ដីបង ថ្ងៃនេះខ្ញុំញ៉ាំ ส้มตำ ឆ្ងាញ់ណាស់");
        assert_eq!(r.repaired_runs, 0);
        assert!(r.residual_thai_chars > 0);
    }

    #[test]
    fn maps_thai_digits_only_when_embedded_in_khmer_word() {
        let r = repair("លេខកូដខ២๓");
        assert_eq!(r.text, "លេខកូដខ២៣");
        assert_eq!(r.cognate_chars_mapped, 1);
    }
}
