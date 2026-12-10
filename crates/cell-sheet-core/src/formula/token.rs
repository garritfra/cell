use crate::model::CellError;

#[derive(Debug, Clone, PartialEq)]
pub enum Token {
    Number(f64),
    StringLit(String),
    Bool(bool),
    CellRef {
        col: String,
        row: String,
        abs_col: bool,
        abs_row: bool,
    },
    Ident(String),
    Plus,
    Minus,
    Star,
    Slash,
    Gt,
    Gte,
    Lt,
    Lte,
    Eq,
    Neq,
    LParen,
    RParen,
    Comma,
    Colon,
}

/// A token together with the zero-based character offset where it starts.
#[derive(Debug, Clone, PartialEq)]
pub struct Spanned {
    pub token: Token,
    pub offset: usize,
}

/// Builds a parse error for the zero-based character `offset`.
pub(crate) fn parse_error(offset: usize) -> CellError {
    CellError::Parse { col: offset + 1 }
}

pub fn tokenize(input: &str) -> Result<Vec<Spanned>, CellError> {
    let mut tokens = Vec::new();
    let chars: Vec<char> = input.chars().collect();
    let mut i = 0;

    while i < chars.len() {
        let start = i;
        let token = match chars[i] {
            ' ' | '\t' => {
                i += 1;
                continue;
            }
            '+' => {
                i += 1;
                Token::Plus
            }
            '-' => {
                i += 1;
                Token::Minus
            }
            '*' => {
                i += 1;
                Token::Star
            }
            '/' => {
                i += 1;
                Token::Slash
            }
            '(' => {
                i += 1;
                Token::LParen
            }
            ')' => {
                i += 1;
                Token::RParen
            }
            ',' => {
                i += 1;
                Token::Comma
            }
            ':' => {
                i += 1;
                Token::Colon
            }
            '>' => {
                if i + 1 < chars.len() && chars[i + 1] == '=' {
                    i += 2;
                    Token::Gte
                } else {
                    i += 1;
                    Token::Gt
                }
            }
            '<' => {
                if i + 1 < chars.len() && chars[i + 1] == '=' {
                    i += 2;
                    Token::Lte
                } else if i + 1 < chars.len() && chars[i + 1] == '>' {
                    i += 2;
                    Token::Neq
                } else {
                    i += 1;
                    Token::Lt
                }
            }
            '=' => {
                i += 1;
                Token::Eq
            }
            '"' => {
                i += 1;
                let text_start = i;
                while i < chars.len() && chars[i] != '"' {
                    i += 1;
                }
                if i >= chars.len() {
                    return Err(parse_error(start));
                }
                let s: String = chars[text_start..i].iter().collect();
                i += 1; // skip closing quote
                Token::StringLit(s)
            }
            c if c == '$' || c.is_ascii_alphabetic() => {
                let mut abs_col = false;
                let mut j = i;

                if chars[j] == '$' {
                    abs_col = true;
                    j += 1;
                }

                let col_start = j;
                while j < chars.len() && chars[j].is_ascii_alphabetic() {
                    j += 1;
                }
                let col: String = chars[col_start..j]
                    .iter()
                    .map(|c| c.to_ascii_uppercase())
                    .collect();

                if col.is_empty() {
                    return Err(parse_error(start));
                }

                let mut abs_row = false;
                if j < chars.len() && chars[j] == '$' {
                    abs_row = true;
                    j += 1;
                }

                let row_start = j;
                while j < chars.len() && chars[j].is_ascii_digit() {
                    j += 1;
                }
                let row: String = chars[row_start..j].iter().collect();
                i = j;

                if !row.is_empty() {
                    Token::CellRef {
                        col,
                        row,
                        abs_col,
                        abs_row,
                    }
                } else if abs_col || abs_row {
                    return Err(parse_error(start));
                } else if col == "TRUE" {
                    Token::Bool(true)
                } else if col == "FALSE" {
                    Token::Bool(false)
                } else {
                    Token::Ident(col)
                }
            }
            c if c.is_ascii_digit() => {
                while i < chars.len() && (chars[i].is_ascii_digit() || chars[i] == '.') {
                    i += 1;
                }
                let s: String = chars[start..i].iter().collect();
                Token::Number(s.parse().map_err(|_| parse_error(start))?)
            }
            _ => return Err(parse_error(start)),
        };
        tokens.push(Spanned {
            token,
            offset: start,
        });
    }

    Ok(tokens)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kinds(input: &str) -> Vec<Token> {
        tokenize(input)
            .unwrap()
            .into_iter()
            .map(|t| t.token)
            .collect()
    }

    #[test]
    fn tokens_record_their_start_offset() {
        let offsets: Vec<usize> = tokenize(" SUM( $A$1 , \"x\")>=10")
            .unwrap()
            .iter()
            .map(|t| t.offset)
            .collect();
        assert_eq!(offsets, vec![1, 4, 6, 11, 13, 16, 17, 19]);
    }

    #[test]
    fn tokenize_errors_report_one_based_column() {
        assert_eq!(tokenize("1 + #"), Err(CellError::Parse { col: 5 }));
        assert_eq!(tokenize("A1 & \"open"), Err(CellError::Parse { col: 4 }));
        assert_eq!(tokenize("1 + \"open"), Err(CellError::Parse { col: 5 }));
        assert_eq!(tokenize("2*$1"), Err(CellError::Parse { col: 3 }));
        assert_eq!(tokenize("2*$A"), Err(CellError::Parse { col: 3 }));
        assert_eq!(tokenize("1+1.2.3"), Err(CellError::Parse { col: 3 }));
    }

    #[test]
    fn tokenize_number() {
        let tokens = kinds("42");
        assert_eq!(tokens, vec![Token::Number(42.0)]);
    }

    #[test]
    fn tokenize_float() {
        let tokens = kinds("3.15");
        assert_eq!(tokens, vec![Token::Number(3.15)]);
    }

    #[test]
    fn tokenize_string() {
        let tokens = kinds("\"hello\"");
        assert_eq!(tokens, vec![Token::StringLit("hello".into())]);
    }

    #[test]
    fn tokenize_cell_ref() {
        let tokens = kinds("A1");
        assert_eq!(
            tokens,
            vec![Token::CellRef {
                col: "A".into(),
                row: "1".into(),
                abs_col: false,
                abs_row: false,
            }]
        );
    }

    #[test]
    fn tokenize_absolute_cell_ref() {
        let tokens = kinds("$A$1");
        assert_eq!(
            tokens,
            vec![Token::CellRef {
                col: "A".into(),
                row: "1".into(),
                abs_col: true,
                abs_row: true,
            }]
        );
    }

    #[test]
    fn tokenize_mixed_ref() {
        let tokens = kinds("$A1");
        assert_eq!(
            tokens,
            vec![Token::CellRef {
                col: "A".into(),
                row: "1".into(),
                abs_col: true,
                abs_row: false,
            }]
        );
    }

    #[test]
    fn tokenize_operators() {
        let tokens = kinds("+-*/");
        assert_eq!(
            tokens,
            vec![Token::Plus, Token::Minus, Token::Star, Token::Slash,]
        );
    }

    #[test]
    fn tokenize_comparison_operators() {
        let tokens = kinds(">>=<<=<>");
        assert_eq!(
            tokens,
            vec![Token::Gt, Token::Gte, Token::Lt, Token::Lte, Token::Neq,]
        );
    }

    #[test]
    fn tokenize_parens_and_comma() {
        let tokens = kinds("(,)");
        assert_eq!(tokens, vec![Token::LParen, Token::Comma, Token::RParen]);
    }

    #[test]
    fn tokenize_colon() {
        let tokens = kinds(":");
        assert_eq!(tokens, vec![Token::Colon]);
    }

    #[test]
    fn tokenize_function_name() {
        let tokens = kinds("SUM(");
        assert_eq!(tokens, vec![Token::Ident("SUM".into()), Token::LParen]);
    }

    #[test]
    fn tokenize_full_formula() {
        let tokens = kinds("SUM(A1:A3)+1");
        assert_eq!(
            tokens,
            vec![
                Token::Ident("SUM".into()),
                Token::LParen,
                Token::CellRef {
                    col: "A".into(),
                    row: "1".into(),
                    abs_col: false,
                    abs_row: false
                },
                Token::Colon,
                Token::CellRef {
                    col: "A".into(),
                    row: "3".into(),
                    abs_col: false,
                    abs_row: false
                },
                Token::RParen,
                Token::Plus,
                Token::Number(1.0),
            ]
        );
    }

    #[test]
    fn tokenize_boolean_true() {
        let tokens = kinds("TRUE");
        assert_eq!(tokens, vec![Token::Bool(true)]);
    }

    #[test]
    fn tokenize_boolean_false() {
        let tokens = kinds("FALSE");
        assert_eq!(tokens, vec![Token::Bool(false)]);
    }

    #[test]
    fn tokenize_equals() {
        let tokens = kinds("=");
        assert_eq!(tokens, vec![Token::Eq]);
    }

    #[test]
    fn tokenize_whitespace_ignored() {
        let tokens = kinds(" A1 + B1 ");
        assert_eq!(
            tokens,
            vec![
                Token::CellRef {
                    col: "A".into(),
                    row: "1".into(),
                    abs_col: false,
                    abs_row: false
                },
                Token::Plus,
                Token::CellRef {
                    col: "B".into(),
                    row: "1".into(),
                    abs_col: false,
                    abs_row: false
                },
            ]
        );
    }

    #[test]
    fn tokenize_lowercase_cell_ref() {
        let tokens = kinds("a1");
        assert_eq!(
            tokens,
            vec![Token::CellRef {
                col: "A".into(),
                row: "1".into(),
                abs_col: false,
                abs_row: false,
            }]
        );
    }

    #[test]
    fn tokenize_mixed_case_cell_ref() {
        let tokens = kinds("Aa10");
        assert_eq!(
            tokens,
            vec![Token::CellRef {
                col: "AA".into(),
                row: "10".into(),
                abs_col: false,
                abs_row: false,
            }]
        );
    }

    #[test]
    fn tokenize_lowercase_function_name() {
        let tokens = kinds("sum(");
        assert_eq!(tokens, vec![Token::Ident("SUM".into()), Token::LParen]);
    }

    #[test]
    fn tokenize_lowercase_boolean_true() {
        let tokens = kinds("true");
        assert_eq!(tokens, vec![Token::Bool(true)]);
    }

    #[test]
    fn tokenize_lowercase_boolean_false() {
        let tokens = kinds("False");
        assert_eq!(tokens, vec![Token::Bool(false)]);
    }

    #[test]
    fn tokenize_multi_letter_col() {
        let tokens = kinds("AA10");
        assert_eq!(
            tokens,
            vec![Token::CellRef {
                col: "AA".into(),
                row: "10".into(),
                abs_col: false,
                abs_row: false,
            }]
        );
    }
}
