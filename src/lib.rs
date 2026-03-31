mod ast;
mod lexer;
mod parser;

use crate::parser::Parser;
pub use ast::*;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum SqlError {
    #[error(transparent)]
    Lexer(#[from] lexer::LexerError),

    #[error(transparent)]
    Parser(#[from] parser::ParserError),
}
pub fn parse(query: &str) -> Result<ast::Query, SqlError> {
    let tokens = lexer::lex(query)?;
    let mut parser = Parser::new(tokens);
    let ast = parser.parse_query()?;
    Ok(ast)
}
