use clap::Parser;
use std::fs::File;
use std::io::{self, BufRead, BufReader, Write};
use std::path::Path;
use zip::write::{FileOptions, ZipWriter};
use zip::CompressionMethod;

// Constants
const START_CODE: &str = "<pre>";
const END_CODE: &str = "</pre>";
const MAX_ROMAN: usize = 20;

// Question types
#[derive(Debug, Clone, Copy, PartialEq)]
enum QuestionType {
    Unknown,
    MultipleChoice, // One correct answer
    TrueFalse,
    Essay,
    MultipleAnswer, // Multiple correct answers
    FillInBlank,
}

// States
#[derive(Debug, Clone, Copy, PartialEq)]
enum State {
    None,
    Question,
    Choice,
    Answer,
}

// Formats
#[derive(Debug, Clone, Copy, PartialEq)]
enum FormatStyle {
    None,
    Unknown,
    Numerical,
    UpperLetter,
    LowerLetter,
    UpperRoman,
    LowerRoman,
}

#[derive(Debug, Clone)]
struct NumFormat {
    style: FormatStyle,
    sep: char,
}

impl Default for NumFormat {
    fn default() -> Self {
        NumFormat {
            style: FormatStyle::Unknown,
            sep: '.',
        }
    }
}

#[derive(Debug, Clone)]
struct Choice {
    id: String,
    correct: bool,
    text: String,
    feedback: Option<String>,
}

impl Choice {
    fn new(id: String, text: String, correct: bool) -> Self {
        Choice {
            id,
            correct,
            text,
            feedback: None,
        }
    }
}

#[derive(Parser, Debug)]
#[command(name = "txt2qti")]
#[command(about = "Turn text-file quizzes into a QTI zip file", long_about = None)]
struct Cli {
    /// Create answerless quizzes
    #[arg(short = 'a', long)]
    no_answers: bool,

    /// Mixed numbering formats
    #[arg(short = 'm', long)]
    mixed_format: bool,

    /// Specify quiz title
    #[arg(short = 't', long)]
    title: Option<String>,

    /// Debug mode
    #[arg(short = 'd', long)]
    debug: bool,

    /// Verbose output
    #[arg(short = 'v', long)]
    verbose: bool,

    /// Input files (if empty, reads from stdin)
    files: Vec<String>,
}

struct Config {
    mixed_format: bool,
    no_answers: bool,
    verbose: bool,
    debug: bool,
    q_format: NumFormat,
    c_format: NumFormat,
}

impl Config {
    fn new(cli: &Cli) -> Self {
        Config {
            mixed_format: cli.mixed_format,
            no_answers: cli.no_answers,
            verbose: cli.verbose,
            debug: cli.debug,
            q_format: NumFormat::default(),
            c_format: NumFormat::default(),
        }
    }
}

const ROMAN_NUMERALS: [&str; MAX_ROMAN] = [
    "I", "II", "III", "IV", "V", "VI", "VII", "VIII", "IX", "X",
    "XI", "XII", "XIII", "XIV", "XV", "XVI", "XVII", "XVIII", "XIX", "XX",
];

fn trim_str(s: &str) -> &str {
    s.trim_end()
}

fn trim_str_punct(s: &str) -> &str {
    s.trim_end_matches(|c: char| c.is_whitespace() || c.is_ascii_punctuation())
}

fn html_safe_str(s: &str) -> String {
    let mut result = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '<' => result.push_str("&lt;"),
            '>' => result.push_str("&gt;"),
            '"' => result.push_str("&quot;"),
            '#' => result.push_str("&#35;"),
            '&' => result.push_str("&amp;"),
            _ => result.push(c),
        }
    }
    result
}

fn next_fmt(num: usize, format: &NumFormat) -> Option<String> {
    match format.style {
        FormatStyle::None | FormatStyle::Unknown => None,
        FormatStyle::Numerical => Some(format!("{}{}", num + 1, format.sep)),
        FormatStyle::UpperLetter => {
            if num < 26 {
                Some(format!("{}{}", (b'A' + num as u8) as char, format.sep))
            } else {
                None
            }
        }
        FormatStyle::LowerLetter => {
            if num < 26 {
                Some(format!("{}{}", (b'a' + num as u8) as char, format.sep))
            } else {
                None
            }
        }
        FormatStyle::UpperRoman => {
            if num < MAX_ROMAN {
                Some(format!("{}{}", ROMAN_NUMERALS[num], format.sep))
            } else {
                None
            }
        }
        FormatStyle::LowerRoman => {
            if num < MAX_ROMAN {
                Some(format!("{}{}", ROMAN_NUMERALS[num].to_lowercase(), format.sep))
            } else {
                None
            }
        }
    }
}

fn manifest_qti_1_2(manifest_id: &str, identifier: &str, title: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<manifest identifier="{}"
  xmlns="http://www.imsglobal.org/xsd/imscp_v1p1"
  xmlns:imsmd="http://www.imsglobal.org/xsd/imsmd_v1p2"
  xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance"
  xsi:schemaLocation="http://www.imsglobal.org/xsd/imscp_v1p1.xsd http://www.imsglobal.org/xsd/imsmd_v1p2p2.xsd">
	<metadata>
		<schema>IMS Content</schema>
		<schemaversion>1.1.3</schemaversion>
		<imsmd:lom>
			<imsmd:general>
				<imsmd:title>
					<imsmd:langstring xml:lang="en-US">{}</imsmd:langstring>
				</imsmd:title>
			</imsmd:general>
		</imsmd:lom>
	</metadata>
	<organizations />
	<resources>
		<resource identifier="RESOURCE1" type="imsqti_xmlv1p1" href="{}.xml">
			<file href="{}.xml"/>
		</resource>
	</resources>
</manifest>
"#,
        manifest_id, title, identifier, identifier
    )
}

fn qti_1_2_header(identifier: &str, title: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<questestinterop
 xmlns="http://www.imsglobal.org/xsd/ims_qtiasiv1p2"
 xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance"
 xsi:schemaLocation="http://www.imsglobal.org/xsd/ims_qtiasiv1p2 http://www.imsglobal.org/xsd/ims_qtiasiv1p2p1.xsd">
 <assessment ident="a{}" title="{}">
  <section ident="root_section">
"#,
        &identifier[1..],
        title
    )
}

fn qti_1_2_footer() -> String {
    r#"  </section>
 </assessment>
</questestinterop>
"#
    .to_string()
}

fn qti_1_2(
    qnum: usize,
    qtype: QuestionType,
    qtext: &str,
    choices: &[Choice],
    ident: &str,
) -> String {
    let mut xml = String::new();
    let numstr = qnum.to_string();

    xml.push_str(&format!(
        r#"<item title="Question {}" ident="txt2qti_{}_q{}">
 <presentation>
  <material>
   <mattext texttype="text/html">
    {}
   </mattext>
  </material>
  <response_lid ident="r{}"{}
"#,
        qnum,
        ident,
        numstr,
        html_safe_str(qtext),
        numstr,
        if qtype == QuestionType::MultipleChoice {
            " rcardinality=\"Single\">"
        } else {
            " rcardinality=\"Multiple\">"
        }
    ));

    xml.push_str("   <render_choice shuffle=\"No\">\n");
    for choice in choices {
        xml.push_str(&format!(
            r#"    <response_label ident="q{}_{}">
     <material><mattext texttype="text/plain">{}</mattext></material>
    </response_label>
"#,
            numstr,
            choice.id,
            html_safe_str(&choice.text)
        ));
    }
    xml.push_str("   </render_choice>\n");
    xml.push_str("  </response_lid>\n");
    xml.push_str(" </presentation>\n");
    xml.push_str(" <resprocessing>\n");
    xml.push_str("  <outcomes>\n");
    xml.push_str(
        "   <decvar maxvalue=\"100\" minvalue=\"0\" varname=\"SCORE\" vartype=\"Integer\" defaultval=\"0\"/>\n",
    );
    xml.push_str("  </outcomes>\n");
    xml.push_str("  <respcondition continue=\"No\">\n");
    xml.push_str("   <conditionvar>\n");

    if qtype == QuestionType::MultipleChoice {
        // Single correct answer
        if let Some(correct_choice) = choices.iter().find(|c| c.correct) {
            xml.push_str(&format!(
                "    <varequal respident=\"r{}\">q{}_{}</varequal>\n",
                numstr, numstr, correct_choice.id
            ));
        }
    } else {
        // Multiple correct answers
        xml.push_str("    <and>\n");
        for choice in choices {
            if !choice.correct {
                xml.push_str(&format!(
                    r#"     <not>
      <varequal respident="r{}_{}">q{}_{}</varequal>
     </not>
"#,
                    numstr, choice.id, numstr, choice.id
                ));
            } else {
                xml.push_str(&format!(
                    "     <varequal respident=\"r{}_{}\">q{}_{}</varequal>\n",
                    numstr, choice.id, numstr, choice.id
                ));
            }
        }
        xml.push_str("    </and>\n");
    }

    xml.push_str("   </conditionvar>\n");
    xml.push_str("   <setvar action=\"Set\" varname=\"SCORE\">100</setvar>\n");
    xml.push_str("  </respcondition>\n");
    xml.push_str(" </resprocessing>\n");
    xml.push_str("</item>\n");

    xml
}

fn process_question(
    qnum: usize,
    qtext: &str,
    choices: &[Choice],
    ident: &str,
) -> String {
    let correct_answers = choices.iter().filter(|c| c.correct).count();
    let qtype = if correct_answers == 1 {
        QuestionType::MultipleChoice
    } else {
        QuestionType::MultipleAnswer
    };

    qti_1_2(qnum, qtype, qtext, choices, ident)
}

fn encode_question(q: &str) -> String {
    let mut result = String::new();
    let mut p = q;

    while !p.is_empty() {
        if let Some(start_pos) = p.find(START_CODE) {
            result.push_str(&p[..start_pos]);
            result.push_str(START_CODE);
            p = &p[start_pos + START_CODE.len()..];

            if let Some(end_pos) = p.find(END_CODE) {
                result.push_str(&html_safe_str(&p[..end_pos]));
                result.push_str(END_CODE);
                p = &p[end_pos + END_CODE.len()..];
            } else {
                result.push_str(&html_safe_str(p));
                result.push_str(END_CODE);
                p = "";
            }
        } else {
            result.push_str(p);
            p = "";
        }
    }

    result
}

fn process_file<R: BufRead>(
    reader: R,
    fname: &str,
    qnum: &mut usize,
    ident: &str,
    config: &mut Config,
) -> io::Result<String> {
    let mut xml = String::new();
    let mut state = State::None;
    let mut question = String::new();
    let mut choice_text = String::new();
    let mut choices: Vec<Choice> = Vec::new();
    let mut after_empty_line = true;
    let mut in_code = false;
    let mut in_block = false;
    let mut answer_known = false;
    let mut correct = false;
    let mut maybe_correct = false;
    let mut choice_num = 0usize;
    let mut curr_choice = String::new();
    let mut next_choice = String::new();
    let mut next_question = String::new();
    let mut first_choice = String::new();
    let mut linenum = 0;

    for line_result in reader.lines() {
        let line = line_result?;
        linenum += 1;
        let trimmed = line.trim_start();
        let len = trimmed.len();

        // Handle code blocks
        let mut working_line = if in_code || in_block {
            line.as_str()
        } else {
            trimmed
        };

        // Check for end code tags
        if working_line.to_lowercase().contains(END_CODE) {
            in_code = false;
        }

        // Check for start code tags
        if working_line.to_lowercase().contains(START_CODE) {
            in_code = true;
        }

        if len > 0 {
            after_empty_line = false;

            match state {
                State::None => {
                    // Detect question format
                    if config.q_format.style == FormatStyle::Unknown {
                        let first_char = working_line.chars().next().unwrap_or(' ');
                        if let Some(second_char) = working_line.chars().nth(1) {
                            if matches!(second_char, '.' | ')' | '-') {
                                match first_char {
                                    'A' => {
                                        config.q_format.style = FormatStyle::UpperLetter;
                                        config.q_format.sep = second_char;
                                        working_line = &working_line[2..];
                                    }
                                    'a' => {
                                        config.q_format.style = FormatStyle::LowerLetter;
                                        config.q_format.sep = second_char;
                                        working_line = &working_line[2..];
                                    }
                                    '1' => {
                                        config.q_format.style = FormatStyle::Numerical;
                                        config.q_format.sep = second_char;
                                        working_line = &working_line[2..];
                                    }
                                    'i' => {
                                        config.q_format.style = FormatStyle::LowerRoman;
                                        config.q_format.sep = second_char;
                                        working_line = &working_line[2..];
                                    }
                                    'I' => {
                                        config.q_format.style = FormatStyle::UpperRoman;
                                        config.q_format.sep = second_char;
                                        working_line = &working_line[2..];
                                    }
                                    _ => {
                                        config.q_format.style = FormatStyle::None;
                                    }
                                }
                            } else {
                                config.q_format.style = FormatStyle::None;
                            }
                        }
                    } else if config.q_format.style != FormatStyle::None {
                        if let Some(nq) = next_fmt(*qnum + 1, &config.q_format) {
                            next_question = nq;
                        }
                    }

                    state = State::Question;
                    if working_line.to_lowercase().starts_with("<block>") {
                        in_block = true;
                        working_line = &working_line[7..];
                    }
                    *qnum += 1;
                    question.push_str(working_line);
                    question.push('\n');
                    answer_known = false;
                    correct = false;
                    maybe_correct = false;
                }

                State::Question => {
                    let mut line_to_process = working_line;
                    maybe_correct = false;

                    if line_to_process.starts_with('*') {
                        maybe_correct = true;
                        line_to_process = &line_to_process[1..];
                    }

                    // Check if this is the first choice
                    if !config.mixed_format && !first_choice.is_empty() {
                        if line_to_process.starts_with(&first_choice) {
                            state = State::Choice;
                            curr_choice = first_choice.clone();
                            choice_num = 1;
                            correct = false;
                            in_code = false;
                            in_block = false;

                            if let Some(nc) = next_fmt(choice_num, &config.c_format) {
                                next_choice = nc;
                            }

                            line_to_process = &line_to_process[first_choice.len()..];
                            if maybe_correct {
                                correct = true;
                                answer_known = true;
                            }
                            choice_text = line_to_process.trim_start().to_string();
                            choice_text.push('\n');
                        } else {
                            question.push_str(working_line);
                            question.push('\n');
                        }
                    } else {
                        // Try to detect first choice
                        let first_char = line_to_process.chars().next().unwrap_or(' ');
                        if let Some(second_char) = line_to_process.chars().nth(1) {
                            if matches!(first_char, 'A' | 'a' | '1' | 'i' | 'I')
                                && (matches!(second_char, '.' | ')' | '-')
                                    || (second_char.is_whitespace()
                                        && !matches!(first_char, 'I' | 'a' | 'A')))
                            {
                                choice_num = 1;
                                correct = false;
                                in_code = false;
                                in_block = false;
                                choice_text.clear();

                                match first_char {
                                    'A' => config.c_format.style = FormatStyle::UpperLetter,
                                    'a' => config.c_format.style = FormatStyle::LowerLetter,
                                    '1' => config.c_format.style = FormatStyle::Numerical,
                                    'i' => config.c_format.style = FormatStyle::LowerRoman,
                                    'I' => config.c_format.style = FormatStyle::UpperRoman,
                                    _ => {}
                                }
                                config.c_format.sep = second_char;
                                state = State::Choice;
                                curr_choice = format!("{}{}", first_char, second_char);
                                first_choice = curr_choice.clone();

                                if let Some(nc) = next_fmt(choice_num, &config.c_format) {
                                    next_choice = nc;
                                }

                                line_to_process = line_to_process[2..].trim_start();
                                if maybe_correct {
                                    correct = true;
                                    answer_known = true;
                                }
                                choice_text = line_to_process.to_string();
                                choice_text.push('\n');
                            } else {
                                question.push_str(working_line);
                                question.push('\n');
                            }
                        } else {
                            question.push_str(working_line);
                            question.push('\n');
                        }
                    }

                    // Check for </block>
                    if state == State::Question {
                        if let Some(pos) = working_line.to_lowercase().find("</block>") {
                            in_block = false;
                            question.truncate(question.len() - working_line.len() - 1);
                            question.push_str(&working_line[..pos]);
                            question.push('\n');
                        }
                    }
                }

                State::Choice => {
                    let mut line_to_process = working_line;
                    if line_to_process.starts_with('*') {
                        maybe_correct = true;
                        line_to_process = &line_to_process[1..];
                    }

                    if line_to_process.starts_with(&next_choice) {
                        // New choice - save previous one
                        choices.push(Choice::new(
                            curr_choice.trim_end_matches(|c: char| {
                                c.is_whitespace() || c.is_ascii_punctuation()
                            })
                            .to_string(),
                            choice_text.trim_end().to_string(),
                            correct,
                        ));
                        choice_text.clear();
                        curr_choice = next_choice.clone();
                        choice_num += 1;
                        line_to_process = &line_to_process[next_choice.len()..];

                        correct = false;
                        if let Some(nc) = next_fmt(choice_num, &config.c_format) {
                            next_choice = nc;
                        }

                        if maybe_correct {
                            correct = true;
                            answer_known = true;
                        }
                        choice_text = line_to_process.trim_start().to_string();
                        choice_text.push('\n');
                    } else if line_to_process.to_lowercase().starts_with("answer") {
                        // Add last choice
                        choices.push(Choice::new(
                            curr_choice.trim_end_matches(|c: char| {
                                c.is_whitespace() || c.is_ascii_punctuation()
                            })
                            .to_string(),
                            choice_text.trim_end().to_string(),
                            correct,
                        ));
                        choice_text.clear();
                        state = State::Answer;

                        // Parse answer identifiers
                        let answer_line = &line_to_process[6..].trim_start();
                        for token in answer_line.split(|c: char| {
                            c.is_whitespace() || matches!(c, ',' | ')' | '-' | ';' | '.')
                        }) {
                            if !token.is_empty() {
                                for choice in &mut choices {
                                    if choice.id.eq_ignore_ascii_case(token) {
                                        choice.correct = true;
                                        answer_known = true;
                                    }
                                }
                            }
                        }
                    } else {
                        choice_text.push_str(working_line);
                        choice_text.push('\n');
                    }
                }

                State::Answer => {
                    // In answer state, just wait for empty line
                }
            }
        } else {
            // Empty line
            if !in_code && !in_block {
                after_empty_line = true;
                if state == State::Answer
                    || (state == State::Choice && (answer_known || config.no_answers))
                {
                    if state != State::Answer {
                        // Add last choice
                        choices.push(Choice::new(
                            curr_choice.trim_end_matches(|c: char| {
                                c.is_whitespace() || c.is_ascii_punctuation()
                            })
                            .to_string(),
                            choice_text.trim_end().to_string(),
                            correct,
                        ));
                    }

                    let eq = encode_question(&question);
                    let q_xml = process_question(*qnum, &eq, &choices, ident);
                    xml.push_str(&q_xml);

                    choices.clear();
                    choice_text.clear();
                    question.clear();
                    state = State::None;
                }
            } else {
                question.push('\n');
            }
        }
    }

    Ok(xml)
}

fn main() -> io::Result<()> {
    let cli = Cli::parse();
    let mut config = Config::new(&cli);

    // Determine title
    let title = if let Some(ref t) = cli.title {
        t.clone()
    } else {
        let now = time::OffsetDateTime::now_utc();
        format!(
            "Quiz {}-{:02}-{:02} {:02}:{:02}",
            now.year(),
            now.month() as u8,
            now.day(),
            now.hour(),
            now.minute()
        )
    };

    // Create zip filename
    let zip_name = title.replace(|c: char| c.is_whitespace(), "_") + ".zip";

    // Create zip file
    let zip_file = File::create(&zip_name)?;
    let mut zip = ZipWriter::new(zip_file);
    let options = FileOptions::default().compression_method(CompressionMethod::Deflated);

    // Generate identifiers
    let (identifier, manifest_id) = if !cli.files.is_empty() {
        let mut content = String::new();
        for file in &cli.files {
            if Path::new(file).exists() {
                content.push_str(file);
            }
        }
        let digest = md5::compute(content.as_bytes());
        (
            format!("i{:x}", digest),
            format!("m{:x}", digest),
        )
    } else {
        let now = time::OffsetDateTime::now_utc();
        let timestamp = format!(
            "stdin{}{}{}{}{}{}",
            now.year(),
            now.month() as u8,
            now.day(),
            now.hour(),
            now.minute(),
            now.second()
        );
        let digest = md5::compute(timestamp.as_bytes());
        (
            format!("i{:x}", digest),
            format!("m{:x}", digest),
        )
    };

    // Create manifest
    let manifest = manifest_qti_1_2(&manifest_id, &identifier, &title);
    zip.start_file("imsmanifest.xml", options)?;
    zip.write_all(manifest.as_bytes())?;

    // Create XML content
    let mut xml = qti_1_2_header(&identifier, &title);
    let mut qnum = 0;

    if !cli.files.is_empty() {
        for file_path in &cli.files {
            if config.verbose {
                eprintln!("-- Processing {}", file_path);
            }

            let file = File::open(file_path)?;
            let reader = BufReader::new(file);

            // Get base filename for identifier
            let base_name = Path::new(file_path)
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("quiz");
            let file_ident = base_name.replace(|c: char| c.is_whitespace(), "_");

            let result = process_file(reader, file_path, &mut qnum, &file_ident, &mut config)?;
            xml.push_str(&result);
        }
    } else {
        if config.verbose {
            eprintln!("-- Reading from standard input");
        }
        let stdin = io::stdin();
        let reader = stdin.lock();
        let result = process_file(reader, "standard input", &mut qnum, "stdin", &mut config)?;
        xml.push_str(&result);
    }

    xml.push_str(&qti_1_2_footer());

    // Write XML to zip
    let archive_fname = format!("{}.xml", identifier);
    zip.start_file(&archive_fname, options)?;
    zip.write_all(xml.as_bytes())?;

    zip.finish()?;

    if config.verbose {
        println!("Created {}", zip_name);
    }

    Ok(())
}
