# txt2qti - Rust Quiz Converter

A Rust implementation of the [txt2qti](https://github.com/sfaroult/txt2qti) tool that converts text-file quizzes into QTI (Question and Test Interoperability) format ZIP files, which can be imported into learning management systems like Blackboard that use the Respondus format.

## Features

- Converts plain text quiz files to QTI 1.2 XML format
- Creates ZIP archives ready for import into LMS platforms
- Supports multiple question formats:
  - Multiple choice (single correct answer)
  - Multiple answer (several correct answers)
  - Various numbering formats (numerical, letters, Roman numerals)
- Handles code blocks with HTML entity encoding
- Supports multiple input files or stdin

## Installation

```bash
cargo build --release
```

The compiled binary will be available at `target/release/txt2qti`

## Usage

```bash
txt2qti [OPTIONS] [FILES...]
```

### Options

- `-a, --no-answers` - Create answerless quizzes
- `-m, --mixed-format` - Mixed numbering formats
- `-t, --title <TITLE>` - Specify quiz title
- `-d, --debug` - Debug mode (also enables verbose)
- `-v, --verbose` - Verbose output
- `-h, --help` - Print help information

### Examples

Convert a single quiz file:
```bash
txt2qti sample_quiz.txt
```

Convert multiple files:
```bash
txt2qti quiz1.txt quiz2.txt quiz3.txt
```

Read from stdin:
```bash
cat quiz.txt | txt2qti
```

Specify a custom title:
```bash
txt2qti -t "Midterm Exam" quiz.txt
```

Verbose output:
```bash
txt2qti -v quiz.txt
```

## Quiz File Format

### Basic Structure

Each question should be separated by an empty line. Questions can be numbered (1., 2., etc.) or unnumbered.

### Answer Choices

Choices can be formatted with:
- Letters: `a.`, `A.`, `a)`, `A)`
- Numbers: `1.`, `2.`, `1)`, `2)`
- Roman numerals: `i.`, `I.`, `i)`, `I)`

### Correct Answers

There are two ways to indicate correct answers:

1. **Respondus format**: Prefix the correct choice with `*`
   ```
   1. What is 2+2?
   a. 3
   *b. 4
   c. 5
   ```

2. **Answer line**: Use an "Answer:" line after all choices
   ```
   1. What is 2+2?
   a. 3
   b. 4
   c. 5

   Answer: b
   ```

### Multiple Correct Answers

For questions with multiple correct answers, list all correct answer identifiers:

```
2. Which are prime numbers?
a. 2
b. 4
c. 5
d. 6

Answer: a, c
```

### Code Blocks

Use `<pre>` and `</pre>` tags to include code blocks. Text within these tags will be HTML-escaped:

```
3. What does this code print?
<pre>
fn main() {
    println!("Hello, world!");
}
</pre>

a. Nothing
b. Hello, world!
c. Error
```

### Block Questions

Use `<block>` and `</block>` tags for multi-paragraph questions:

```
4. <block>
Consider the following scenario:

A user wants to create a database...

What is the best approach?
</block>

a. Option A
b. Option B
```

## Example Quiz File

See `sample_quiz.txt` for a complete example with different question types and formats.

## Output

The tool generates a ZIP file containing:
- `imsmanifest.xml` - QTI manifest file
- `<identifier>.xml` - Quiz questions in QTI 1.2 format

The ZIP file name is based on the quiz title (defaulting to a timestamp if not specified).

## Differences from the C Version

This Rust implementation provides:
- Memory safety through Rust's ownership system
- Better error handling with Result types
- Modern dependency management with Cargo
- Cross-platform compatibility
- More idiomatic string handling (no manual buffer management)

## Dependencies

- `clap` - Command-line argument parsing
- `zip` - ZIP file creation
- `md5` - MD5 hashing for identifiers
- `time` - Timestamp generation

## License

This is a Rust port of the original C program by Stéphane Faroult. The original used miniz and MD5 implementations found on the web.

## Contributing

Contributions are welcome! Please feel free to submit issues or pull requests.