use std::iter::Peekable;
use thiserror::Error;

#[derive(Error, Debug)]
pub enum LexerError {
    #[error("unterminated literal at postiion {position}")]
    UnterminatedLiteral { position: usize },

    #[error("unterminated literal at position {position}")]
    UnterminatedIdentifier { position: usize },

    #[error("unsupported escape character \\{character} at postiion {position}")]
    UnsupportedEscapeCharacter { position: usize, character: char },

    #[error("invalid character at the start of identifier {position}")]
    InvalidIdentifierStartChar { position: usize, ch: char },

    #[error("invalid character '{ch}' in indentifier at position {position}")]
    InvalidIdentifierChar { position: usize, ch: char },

    #[error("expected a digit at {position} but found'{ch}'")]
    InvalidNumber { position: usize, ch: char },

    #[error("invalid chracter {ch} found at {position}")]
    InvalidCharacter { position: usize, ch: char },
}

pub type LexerResult<T> = Result<T, LexerError>;

/// Token produced by the sql lexer
#[derive(Debug, PartialEq, Clone)]
pub struct Token {
    pub kind: TokenKind,
    // byte offset where this token starts
    pub start: usize,
    // byte offset where the token ends(exclusive)
    pub end: usize,
}

// The type of slq token
#[derive(Debug, PartialEq, Clone)]
pub enum TokenKind {
    Literal(String),
    QuotedIdentifier(String),
    Identifier(String),
    Integer(i64),
    Number(f64),

    Plus,
    Minus,
    Asterisk,
    Slash,
    Mod,
    Exponent,

    Equal,
    NotEqual,
    GreaterThan,
    GreaterThanOrEqual,
    LesserThan,
    LesserThanOrEqual,

    LeftParen,
    RightParen,
    LeftBracket,
    RightBracket,

    Comma,
    Period,
    SemiColon,

    Select,
    Distinct,
    As,
    From,

    Join,
    Inner,
    Left,
    Right,
    Outer,
    Cross,
    On,

    Where,
    Having,

    Order,
    By,
    Asc,
    Desc,

    Limit,
    Offset,

    And,
    Or,
    Not,

    Null,
    True,
    False,

    Between,
    In,
    Is,
    Like,
    ILike,

    Count,
    Sum,
    Avg,
    Min,
    Max,
    Group,

    Eof,
}

// to get token from string
fn get_keyword(input: &str) -> Option<TokenKind> {
    if input.eq_ignore_ascii_case("select") {
        Some(TokenKind::Select)
    } else if input.eq_ignore_ascii_case("distinct") {
        Some(TokenKind::Distinct)
    } else if input.eq_ignore_ascii_case("as") {
        Some(TokenKind::As)
    } else if input.eq_ignore_ascii_case("from") {
        Some(TokenKind::From)
    } else if input.eq_ignore_ascii_case("join") {
        Some(TokenKind::Join)
    } else if input.eq_ignore_ascii_case("inner") {
        Some(TokenKind::Inner)
    } else if input.eq_ignore_ascii_case("left") {
        Some(TokenKind::Left)
    } else if input.eq_ignore_ascii_case("right") {
        Some(TokenKind::Right)
    } else if input.eq_ignore_ascii_case("outer") {
        Some(TokenKind::Outer)
    } else if input.eq_ignore_ascii_case("cross") {
        Some(TokenKind::Cross)
    } else if input.eq_ignore_ascii_case("on") {
        Some(TokenKind::On)
    } else if input.eq_ignore_ascii_case("where") {
        Some(TokenKind::Where)
    } else if input.eq_ignore_ascii_case("having") {
        Some(TokenKind::Having)
    } else if input.eq_ignore_ascii_case("order") {
        Some(TokenKind::Order)
    } else if input.eq_ignore_ascii_case("by") {
        Some(TokenKind::By)
    } else if input.eq_ignore_ascii_case("asc") {
        Some(TokenKind::Asc)
    } else if input.eq_ignore_ascii_case("desc") {
        Some(TokenKind::Desc)
    } else if input.eq_ignore_ascii_case("limit") {
        Some(TokenKind::Limit)
    } else if input.eq_ignore_ascii_case("offset") {
        Some(TokenKind::Offset)
    } else if input.eq_ignore_ascii_case("and") {
        Some(TokenKind::And)
    } else if input.eq_ignore_ascii_case("or") {
        Some(TokenKind::Or)
    } else if input.eq_ignore_ascii_case("not") {
        Some(TokenKind::Not)
    } else if input.eq_ignore_ascii_case("null") {
        Some(TokenKind::Null)
    } else if input.eq_ignore_ascii_case("true") {
        Some(TokenKind::True)
    } else if input.eq_ignore_ascii_case("false") {
        Some(TokenKind::False)
    } else if input.eq_ignore_ascii_case("between") {
        Some(TokenKind::Between)
    } else if input.eq_ignore_ascii_case("in") {
        Some(TokenKind::In)
    } else if input.eq_ignore_ascii_case("is") {
        Some(TokenKind::Is)
    } else if input.eq_ignore_ascii_case("like") {
        Some(TokenKind::Like)
    } else if input.eq_ignore_ascii_case("ilike") {
        Some(TokenKind::ILike)
    } else if input.eq_ignore_ascii_case("count") {
        Some(TokenKind::Count)
    } else if input.eq_ignore_ascii_case("sum") {
        Some(TokenKind::Sum)
    } else if input.eq_ignore_ascii_case("min") {
        Some(TokenKind::Min)
    } else if input.eq_ignore_ascii_case("max") {
        Some(TokenKind::Max)
    } else if input.eq_ignore_ascii_case("avg") {
        Some(TokenKind::Avg)
    } else if input.eq_ignore_ascii_case("group") {
        Some(TokenKind::Group)
    } else {
        None
    }
}

// extract literal
fn extract_literal<I>(char_iter: &mut Peekable<I>, start: usize) -> LexerResult<TokenKind>
where
    I: Iterator<Item = (usize, char)>,
{
    let mut result = String::new();
    loop {
        match char_iter.next() {
            None => return Err(LexerError::UnterminatedLiteral { position: start }),
            Some((_, '\'')) => {
                break;
            }
            Some((_, '\\')) => {
                match char_iter.peek() {
                    Some((_, 'n')) => {
                        result.push('\n');
                    }
                    Some((_, 't')) => {
                        result.push('\t');
                    }
                    Some((_, '\'')) => {
                        result.push('\'');
                    }
                    Some((_, '\\')) => {
                        result.push('\\');
                    }
                    Some((pos, c)) => {
                        return Err(LexerError::UnsupportedEscapeCharacter {
                            position: *pos,
                            character: *c,
                        });
                    }

                    None => return Err(LexerError::UnterminatedLiteral { position: start }),
                };
                char_iter.next();
            }
            Some((_, nc)) => {
                result.push(nc);
            }
        }
    }
    Ok(TokenKind::Literal(result))
}

// extract quoted identifier
fn extract_quoted_identifier<I>(char_iter: &mut Peekable<I>, start: usize) -> LexerResult<TokenKind>
where
    I: Iterator<Item = (usize, char)>,
{
    let mut result = String::new();
    loop {
        match char_iter.next() {
            None => return Err(LexerError::UnterminatedIdentifier { position: start }),
            Some((_, '"')) => {
                break;
            }
            Some((_, '\\')) => {
                match char_iter.peek() {
                    Some((_, 'n')) => {
                        result.push('\n');
                    }
                    Some((_, 't')) => {
                        result.push('\t');
                    }
                    Some((_, '"')) => {
                        result.push('"');
                    }
                    Some((_, '\\')) => {
                        result.push('\\');
                    }
                    Some((pos, c)) => {
                        return Err(LexerError::UnsupportedEscapeCharacter {
                            position: *pos,
                            character: *c,
                        });
                    }

                    None => return Err(LexerError::UnterminatedLiteral { position: start }),
                };
                char_iter.next();
            }
            Some((_, nc)) => {
                result.push(nc);
            }
        }
    }
    Ok(TokenKind::QuotedIdentifier(result))
}

fn valid_identifier_character(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

fn extract_identifier<I>(char_iter: &mut Peekable<I>, first_char: char) -> LexerResult<TokenKind>
where
    I: Iterator<Item = (usize, char)>,
{
    assert!(first_char.is_alphabetic());

    let mut result = String::new();
    result.push(first_char);

    while let Some((_, next_char)) = char_iter.peek() {
        if valid_identifier_character(*next_char) {
            result.push(*next_char);
            char_iter.next();
        } else {
            break;
        }
    }

    if let Some(key_token) = get_keyword(&result) {
        Ok(key_token)
    } else {
        Ok(TokenKind::Identifier(result))
    }
}

fn extract_number<I>(char_iter: &mut Peekable<I>, first_char: char) -> LexerResult<TokenKind>
where
    I: Iterator<Item = (usize, char)>,
{
    assert!(first_char.is_numeric());

    let mut decimal_present = false;
    let mut result = String::new();
    result.push(first_char);

    while let Some((_, next_char)) = char_iter.peek() {
        if next_char.is_numeric() {
            result.push(*next_char);
        } else if *next_char == '.' && !decimal_present {
            decimal_present = true;
            result.push(*next_char);
        } else {
            break;
        }
        char_iter.next();
    }

    if decimal_present {
        let num = result
            .parse::<f64>()
            .expect("number string should contain only digits or decimal");
        Ok(TokenKind::Number(num))
    } else {
        let num = result
            .parse::<i64>()
            .expect("integer string should contain digits");
        Ok(TokenKind::Integer(num))
    }
}

/// #Errors
/// - SqlError::UnterminatedString - quoted string missing closing quotation
/// - SqlResult::UnexpectedToken - unrecognized character
pub fn lex(input: &str) -> LexerResult<Vec<Token>> {
    let mut char_iter = input.char_indices().peekable();
    let mut result = vec![];

    while let Some((start, c)) = char_iter.next() {
        let token_kind = match c {
            '+' => TokenKind::Plus,
            '-' => TokenKind::Minus,
            '*' => TokenKind::Asterisk,
            '/' => TokenKind::Slash,
            '%' => TokenKind::Mod,
            '^' => TokenKind::Exponent,

            '(' => TokenKind::LeftParen,
            ')' => TokenKind::RightParen,
            '[' => TokenKind::LeftBracket,
            ']' => TokenKind::RightBracket,

            ',' => TokenKind::Comma,
            '.' => TokenKind::Period,
            ';' => TokenKind::SemiColon,

            '<' if char_iter.peek().is_some_and(|(_, nc)| *nc == '=') => {
                char_iter.next();
                TokenKind::LesserThanOrEqual
            }
            '>' if char_iter.peek().is_some_and(|(_, nc)| *nc == '=') => {
                char_iter.next();
                TokenKind::GreaterThanOrEqual
            }
            '=' => TokenKind::Equal,

            '<' => TokenKind::LesserThan,
            '>' => TokenKind::GreaterThan,

            '!' if char_iter.peek().is_some_and(|(_, nc)| nc == &'=') => {
                char_iter.next();
                TokenKind::NotEqual
            }
            '"' => extract_quoted_identifier(&mut char_iter, start)?,
            '\'' => extract_literal(&mut char_iter, start)?,
            // first character is already consumed by the iterator
            c if c.is_alphabetic() => extract_identifier(&mut char_iter, c)?,
            c if c.is_numeric() => extract_number(&mut char_iter, c)?,

            c if c.is_whitespace() => {
                continue;
            }
            c => {
                return Err(LexerError::InvalidCharacter {
                    position: start,
                    ch: c,
                });
            }
        };

        let end = char_iter.peek().map_or(input.len(), |(end, _)| *end);
        result.push(Token {
            kind: token_kind,
            start,
            end,
        });
    }
    result.push(Token {
        kind: TokenKind::Eof,
        start: input.len(),
        end: input.len(),
    });
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_extract_literal_with_character_escapes() {
        //actual string -
        //lol
        //  \\ \'
        let raw_literal = r#"'lol\n \t \\ \''"#;
        let mut iter = raw_literal.char_indices().peekable();
        iter.next();

        let result = extract_literal(&mut iter, 0).unwrap();
        assert_eq!(result, TokenKind::Literal("lol\n \t \\ '".to_string()))
    }

    #[test]
    fn test_extract_quoted_identifier_with_character_escapes() {
        let raw_quoted_identifier = r#""select\n\"\t\\""#;
        let mut iter = raw_quoted_identifier.char_indices().peekable();
        iter.next();

        let result = extract_quoted_identifier(&mut iter, 0).unwrap();
        let expected_result = "select\n\"\t\\";
        assert_eq!(
            result,
            TokenKind::QuotedIdentifier(expected_result.to_string()),
        )
    }

    #[test]
    fn test_extract_integer() {
        let raw_integer = "89766";
        let mut iter = raw_integer.char_indices().peekable();
        let (_, first_char) = iter.next().unwrap();

        let result = extract_number(&mut iter, first_char).unwrap();
        let expected_result = TokenKind::Integer(89766);
        assert_eq!(result, expected_result,)
    }

    #[test]
    fn test_extract_number() {
        let raw_number = "3.5";
        let mut iter = raw_number.char_indices().peekable();
        let (_, first_char) = iter.next().unwrap();

        let result = extract_number(&mut iter, first_char).unwrap();
        let expected_result = TokenKind::Number(3.5);
        assert_eq!(result, expected_result,)
    }

    #[test]
    fn test_extract_identifier() {
        let raw_ident = "table";
        let mut iter = raw_ident.char_indices().peekable();
        let (_, first_char) = iter.next().unwrap();

        let result = extract_identifier(&mut iter, first_char).unwrap();
        let expected_result = TokenKind::Identifier("table".to_string());
        assert_eq!(result, expected_result,)
    }

    #[test]
    fn test_extract_keyword() {
        let raw_query = "select";
        let mut iter = raw_query.char_indices().peekable();
        let (_, first_char) = iter.next().unwrap();

        let result = extract_identifier(&mut iter, first_char).unwrap();
        let expected_result = TokenKind::Select;
        assert_eq!(result, expected_result,)
    }

    #[test]
    fn test_select_with_arithmetic_operator() {
        let raw_query = "select (a+b - (c/d) * (f^e))%g , * FROM \"table.lol\" ;";
        let result = lex(raw_query).unwrap();

        let expected_result = vec![
            Token {
                kind: TokenKind::Select,
                start: 0,
                end: 6,
            },
            Token {
                kind: TokenKind::LeftParen,
                start: 7,
                end: 8,
            },
            Token {
                kind: TokenKind::Identifier("a".to_string()),
                start: 8,
                end: 9,
            },
            Token {
                kind: TokenKind::Plus,
                start: 9,
                end: 10,
            },
            Token {
                kind: TokenKind::Identifier("b".to_string()),
                start: 10,
                end: 11,
            },
            Token {
                kind: TokenKind::Minus,
                start: 12,
                end: 13,
            },
            Token {
                kind: TokenKind::LeftParen,
                start: 14,
                end: 15,
            },
            Token {
                kind: TokenKind::Identifier("c".to_string()),
                start: 15,
                end: 16,
            },
            Token {
                kind: TokenKind::Slash,
                start: 16,
                end: 17,
            },
            Token {
                kind: TokenKind::Identifier("d".to_string()),
                start: 17,
                end: 18,
            },
            Token {
                kind: TokenKind::RightParen,
                start: 18,
                end: 19,
            },
            Token {
                kind: TokenKind::Asterisk,
                start: 20,
                end: 21,
            },
            Token {
                kind: TokenKind::LeftParen,
                start: 22,
                end: 23,
            },
            Token {
                kind: TokenKind::Identifier("f".to_string()),
                start: 23,
                end: 24,
            },
            Token {
                kind: TokenKind::Exponent,
                start: 24,
                end: 25,
            },
            Token {
                kind: TokenKind::Identifier("e".to_string()),
                start: 25,
                end: 26,
            },
            Token {
                kind: TokenKind::RightParen,
                start: 26,
                end: 27,
            },
            Token {
                kind: TokenKind::RightParen,
                start: 27,
                end: 28,
            },
            Token {
                kind: TokenKind::Mod,
                start: 28,
                end: 29,
            },
            Token {
                kind: TokenKind::Identifier("g".to_string()),
                start: 29,
                end: 30,
            },
            Token {
                kind: TokenKind::Comma,
                start: 31,
                end: 32,
            },
            Token {
                kind: TokenKind::Asterisk,
                start: 33,
                end: 34,
            },
            Token {
                kind: TokenKind::From,
                start: 35,
                end: 39,
            },
            Token {
                kind: TokenKind::QuotedIdentifier("table.lol".to_string()),
                start: 40,
                end: 51,
            },
            Token {
                kind: TokenKind::SemiColon,
                start: 52,
                end: 53,
            },
            Token {
                kind: TokenKind::Eof,
                start: 53,
                end: 53,
            },
        ];
        assert_eq!(result, expected_result,)
    }

    #[test]
    fn test_select_with_comparison_operator() {
        let raw_query = "select * from table Where a =b AND a!=b AND a>=b OR a<=b AND a is not null or a like 'lol' and a ilike 'lol' a in ('deleted') and c between 10 AND 50;";
        let result: Vec<TokenKind> = lex(raw_query)
            .unwrap()
            .into_iter()
            .map(|elem| elem.kind)
            .collect();

        let expected_result = vec![
            TokenKind::Select,
            TokenKind::Asterisk,
            TokenKind::From,
            TokenKind::Identifier("table".to_string()),
            TokenKind::Where,
            TokenKind::Identifier("a".to_string()),
            TokenKind::Equal,
            TokenKind::Identifier("b".to_string()),
            TokenKind::And,
            TokenKind::Identifier("a".to_string()),
            TokenKind::NotEqual,
            TokenKind::Identifier("b".to_string()),
            TokenKind::And,
            TokenKind::Identifier("a".to_string()),
            TokenKind::GreaterThanOrEqual,
            TokenKind::Identifier("b".to_string()),
            TokenKind::Or,
            TokenKind::Identifier("a".to_string()),
            TokenKind::LesserThanOrEqual,
            TokenKind::Identifier("b".to_string()),
            TokenKind::And,
            TokenKind::Identifier("a".to_string()),
            TokenKind::Is,
            TokenKind::Not,
            TokenKind::Null,
            TokenKind::Or,
            TokenKind::Identifier("a".to_string()),
            TokenKind::Like,
            TokenKind::Literal("lol".to_string()),
            TokenKind::And,
            TokenKind::Identifier("a".to_string()),
            TokenKind::ILike,
            TokenKind::Literal("lol".to_string()),
            TokenKind::Identifier("a".to_string()),
            TokenKind::In,
            TokenKind::LeftParen,
            TokenKind::Literal("deleted".to_string()),
            TokenKind::RightParen,
            TokenKind::And,
            TokenKind::Identifier("c".to_string()),
            TokenKind::Between,
            TokenKind::Integer(10),
            TokenKind::And,
            TokenKind::Integer(50),
            TokenKind::SemiColon,
            TokenKind::Eof,
        ];
        assert_eq!(result, expected_result)
    }

    #[test]
    fn test_select_with_agg_query() {
        let raw_query = "select count(a), sum(b), avg(c), min(a), max(b) from table group by a,b,c";
        let result: Vec<TokenKind> = lex(raw_query)
            .unwrap()
            .into_iter()
            .map(|elem| elem.kind)
            .collect();

        let expected_result = vec![
            TokenKind::Select,
            TokenKind::Count, // Keyword
            TokenKind::LeftParen,
            TokenKind::Identifier("a".to_string()),
            TokenKind::RightParen,
            TokenKind::Comma,
            TokenKind::Sum,
            TokenKind::LeftParen,
            TokenKind::Identifier("b".to_string()),
            TokenKind::RightParen,
            TokenKind::Comma,
            TokenKind::Avg,
            TokenKind::LeftParen,
            TokenKind::Identifier("c".to_string()),
            TokenKind::RightParen,
            TokenKind::Comma,
            TokenKind::Min,
            TokenKind::LeftParen,
            TokenKind::Identifier("a".to_string()),
            TokenKind::RightParen,
            TokenKind::Comma,
            TokenKind::Max,
            TokenKind::LeftParen,
            TokenKind::Identifier("b".to_string()),
            TokenKind::RightParen,
            TokenKind::From,
            TokenKind::Identifier("table".to_string()),
            TokenKind::Group,
            TokenKind::By,
            TokenKind::Identifier("a".to_string()),
            TokenKind::Comma,
            TokenKind::Identifier("b".to_string()),
            TokenKind::Comma,
            TokenKind::Identifier("c".to_string()),
            TokenKind::Eof,
        ];
        assert_eq!(result, expected_result)
    }
}
