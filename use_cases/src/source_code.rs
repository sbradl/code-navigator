use std::collections::BTreeSet;

use tree_sitter::{Node as SyntaxNode, Parser};

/// A class, interface, function or method found in a source file.
#[derive(Debug, Default, PartialEq)]
pub(crate) struct Declaration {
    pub name: String,
    /// A class, struct, interface, enum or type alias; otherwise a function or method.
    pub is_type: bool,
    /// A Rust `impl` block: its methods belong to the type it names.
    pub is_impl: bool,
    pub line: usize,
    pub last_line: usize,
    pub members: Vec<Declaration>,
    /// Every name the code uses; the ones naming a class lead to it.
    pub used_names: BTreeSet<String>,
    /// The names of the functions and methods the code calls.
    pub called_names: BTreeSet<String>,
}

pub(crate) struct Language {
    grammar: tree_sitter::Language,
    types: &'static [&'static str],
    members: &'static [&'static str],
    /// Functions outside any type.
    functions: &'static [&'static str],
    call: &'static str,
    /// Managed C++ only parses after its keywords are made plain C++.
    is_cpp: bool,
}

impl Language {
    /// The language of a source file, by its extension.
    pub fn of(file_name: &str) -> Option<Language> {
        let extension = file_name.rsplit_once('.')?.1.to_lowercase();
        match extension.as_str() {
            "cs" => Some(Self::csharp()),
            "ts" | "mts" | "cts" | "js" | "mjs" | "cjs" => Some(Self::typescript(
                tree_sitter_typescript::LANGUAGE_TYPESCRIPT.into(),
            )),
            "tsx" | "jsx" => Some(Self::typescript(
                tree_sitter_typescript::LANGUAGE_TSX.into(),
            )),
            "cpp" | "cxx" | "cc" | "c" | "h" | "hpp" | "hxx" | "inl" => Some(Self::cpp()),
            "rs" => Some(Self::rust()),
            _ => None,
        }
    }

    fn csharp() -> Language {
        Language {
            grammar: tree_sitter_c_sharp::LANGUAGE.into(),
            types: &[
                "class_declaration",
                "struct_declaration",
                "interface_declaration",
                "record_declaration",
                "enum_declaration",
            ],
            members: &[
                "method_declaration",
                "constructor_declaration",
                "property_declaration",
            ],
            functions: &[],
            call: "invocation_expression",
            is_cpp: false,
        }
    }

    fn typescript(grammar: tree_sitter::Language) -> Language {
        Language {
            grammar,
            types: &[
                "class_declaration",
                "abstract_class_declaration",
                "interface_declaration",
                "enum_declaration",
                "type_alias_declaration",
            ],
            members: &[
                "method_definition",
                "method_signature",
                "abstract_method_signature",
            ],
            functions: &["function_declaration"],
            call: "call_expression",
            is_cpp: false,
        }
    }

    fn cpp() -> Language {
        Language {
            grammar: tree_sitter_cpp::LANGUAGE.into(),
            types: &["class_specifier", "struct_specifier", "enum_specifier"],
            members: &["function_definition"],
            functions: &["function_definition"],
            call: "call_expression",
            is_cpp: true,
        }
    }

    /// `impl Shop` hands its methods to `Shop`; see `with_impls_merged`.
    fn rust() -> Language {
        Language {
            grammar: tree_sitter_rust::LANGUAGE.into(),
            types: &[
                "struct_item",
                "enum_item",
                "union_item",
                "trait_item",
                "type_item",
                "impl_item",
            ],
            members: &["function_item", "function_signature_item"],
            functions: &["function_item"],
            call: "call_expression",
            is_cpp: false,
        }
    }

    /// The declarations of `source`; what the parser cannot read is left out.
    pub fn declarations(&self, source: &str) -> Vec<Declaration> {
        let source = match self.is_cpp {
            true => plain_cpp(source),
            false => source.to_string(),
        };
        let mut parser = Parser::new();
        if parser.set_language(&self.grammar).is_err() {
            return Vec::new();
        }
        let Some(tree) = parser.parse(&source, None) else {
            return Vec::new();
        };
        let mut found = Vec::new();
        self.find(tree.root_node(), &Code(&source), false, &mut found);
        with_impls_merged(found)
    }

    /// Types anywhere, and functions outside types.
    fn find(&self, node: SyntaxNode, code: &Code, inside_type: bool, found: &mut Vec<Declaration>) {
        let is_type = self.types.contains(&node.kind());
        let is_function = !inside_type && self.functions.contains(&node.kind());
        if (is_type || is_function)
            && let Some(declaration) = self.declaration(node, code)
        {
            found.push(declaration);
        }
        if is_function {
            return;
        }
        let mut cursor = node.walk();
        for child in node.named_children(&mut cursor) {
            self.find(child, code, inside_type || is_type, found);
        }
    }

    fn declaration(&self, node: SyntaxNode, code: &Code) -> Option<Declaration> {
        let mut declaration = Declaration {
            name: code.name_of(node)?,
            is_type: self.types.contains(&node.kind()),
            is_impl: node.kind() == "impl_item",
            line: node.start_position().row + 1,
            last_line: node.end_position().row + 1,
            ..Declaration::default()
        };
        self.read_body(node, code, &mut declaration, true);
        Some(declaration)
    }

    /// Collects the names used and called, and the members; nested types and members keep their own names.
    fn read_body(
        &self,
        node: SyntaxNode,
        code: &Code,
        declaration: &mut Declaration,
        is_root: bool,
    ) {
        if !is_root && self.types.contains(&node.kind()) {
            return;
        }
        if !is_root && self.members.contains(&node.kind()) {
            declaration.members.extend(self.declaration(node, code));
            return;
        }
        self.read_names(node, code, declaration);
        let mut cursor = node.walk();
        for child in node.named_children(&mut cursor) {
            self.read_body(child, code, declaration, false);
        }
    }

    fn read_names(&self, node: SyntaxNode, code: &Code, declaration: &mut Declaration) {
        if matches!(node.kind(), "identifier" | "type_identifier") && !is_member_name(node) {
            declaration.used_names.insert(code.text(node).to_string());
        }
        if node.kind() == self.call {
            let called = node
                .child_by_field_name("function")
                .map(|function| last_word(code.text(function)));
            declaration
                .called_names
                .extend(called.filter(|name| !name.is_empty()));
        }
    }
}

/// Each impl block's members and names go to the type of the same name in the file.
/// An impl of a type declared elsewhere stays a type node of its own, after the file's
/// other declarations, and the impls of one such type share that node.
fn with_impls_merged(mut declarations: Vec<Declaration>) -> Vec<Declaration> {
    declarations.sort_by_key(|declaration| declaration.is_impl);
    let mut merged: Vec<Declaration> = Vec::new();
    for declaration in declarations {
        let same_type = merged
            .iter_mut()
            .find(|known| known.is_type && known.name == declaration.name);
        match same_type {
            Some(same_type) if declaration.is_impl => same_type.absorb(declaration),
            _ => merged.push(declaration),
        }
    }
    merged
}

impl Declaration {
    fn absorb(&mut self, impl_block: Declaration) {
        self.members.extend(impl_block.members);
        self.used_names.extend(impl_block.used_names);
        self.called_names.extend(impl_block.called_names);
    }
}

/// In C#, `order.Status` names a member of `order`, not the type `Status`.
fn is_member_name(node: SyntaxNode) -> bool {
    node.parent().is_some_and(|parent| {
        parent.kind() == "member_access_expression"
            && parent.child_by_field_name("name") == Some(node)
    })
}

struct Code<'a>(&'a str);

impl Code<'_> {
    fn text(&self, node: SyntaxNode) -> &str {
        &self.0[node.byte_range()]
    }

    /// The `name` of a declaration, the name a C++ function's declarator gives,
    /// like `Shop::sell`, or the `type` of a Rust `impl` block without generics: `Shop<T>` is `Shop`.
    fn name_of(&self, node: SyntaxNode) -> Option<String> {
        if let Some(name) = node.child_by_field_name("name") {
            return Some(self.text(name).to_string());
        }
        let Some(mut declarator) = node.child_by_field_name("declarator") else {
            let implemented = self.text(node.child_by_field_name("type")?);
            return Some(implemented.split('<').next()?.to_string());
        };
        while let Some(inner) = declarator.child_by_field_name("declarator") {
            declarator = inner;
        }
        Some(self.text(declarator).to_string())
    }
}

/// `this.billing.charge<Order>` calls `charge`.
fn last_word(function: &str) -> String {
    let function = function.split('<').next().unwrap_or_default();
    let is_word = |character: char| character.is_alphanumeric() || character == '_';
    function
        .rsplit(|character| !is_word(character))
        .next()
        .unwrap_or_default()
        .to_string()
}

/// Managed C++ keywords, longest first, and the plain C++ that replaces them.
const MANAGED_CPP: [(&str, &str); 14] = [
    ("public interface class", "class"),
    ("public value struct", "struct"),
    ("public value class", "class"),
    ("public ref struct", "struct"),
    ("public ref class", "class"),
    ("public enum class", "enum class"),
    ("private ref class", "class"),
    ("interface class", "class"),
    ("value struct", "struct"),
    ("value class", "class"),
    ("ref struct", "struct"),
    ("ref class", "class"),
    ("gcnew", "new"),
    ("^", "*"),
];

/// Padded to the same length, so lines and columns stay where they are.
fn plain_cpp(source: &str) -> String {
    MANAGED_CPP
        .iter()
        .fold(source.to_string(), |source, (managed, plain)| {
            source.replace(managed, &format!("{plain:>width$}", width = managed.len()))
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(declarations: &[Declaration]) -> Vec<&str> {
        declarations
            .iter()
            .map(|declaration| declaration.name.as_str())
            .collect()
    }

    #[test]
    fn csharp_classes_have_their_methods_lines_and_the_names_they_use() {
        let source = "namespace Shop;\n\npublic class Cart\n{\n    private Billing billing;\n\n    public void Checkout()\n    {\n        billing.Charge(Total());\n    }\n}\n";

        let declarations = Language::of("Cart.cs").unwrap().declarations(source);

        let cart = &declarations[0];
        assert_eq!(
            (cart.name.as_str(), cart.line, cart.last_line),
            ("Cart", 3, 11)
        );
        assert!(cart.used_names.contains("Billing"));
        let checkout = &cart.members[0];
        assert_eq!((checkout.name.as_str(), checkout.line), ("Checkout", 7));
        assert_eq!(
            checkout.called_names,
            BTreeSet::from(["Charge".to_string(), "Total".to_string()])
        );
    }

    #[test]
    fn typescript_finds_exported_classes_interfaces_and_functions() {
        let source = "import { Billing } from './billing';\n\nexport interface Item { price: number }\n\nexport class Cart {\n  constructor(private billing: Billing) {}\n  checkout(): void { this.billing.charge(); }\n}\n\nexport function total(items: Item[]) { return 0; }\n";

        let declarations = Language::of("cart.ts").unwrap().declarations(source);

        assert_eq!(names(&declarations), vec!["Item", "Cart", "total"]);
        assert_eq!(
            names(&declarations[1].members),
            vec!["constructor", "checkout"]
        );
        assert!(declarations[1].members[1].called_names.contains("charge"));
    }

    #[test]
    fn tsx_parses_components() {
        let source = "export function Cart() { return <div>{total()}</div>; }\n";

        let declarations = Language::of("Cart.tsx").unwrap().declarations(source);

        assert_eq!(names(&declarations), vec!["Cart"]);
        assert!(declarations[0].called_names.contains("total"));
    }

    #[test]
    fn managed_cpp_classes_and_out_of_class_methods_are_found() {
        let source = "public ref class Bridge\n{\npublic:\n    void Open() { auto shop = gcnew Shop(); }\n};\n\nvoid Bridge::Close()\n{\n    Shop^ shop = nullptr;\n}\n";

        let declarations = Language::of("Bridge.cpp").unwrap().declarations(source);

        assert_eq!(names(&declarations), vec!["Bridge", "Bridge::Close"]);
        assert_eq!(names(&declarations[0].members), vec!["Open"]);
        assert!(declarations[1].used_names.contains("Shop"));
    }

    #[test]
    fn rust_types_hold_the_methods_of_their_impl_blocks_and_functions_stand_alone() {
        let source = "pub struct Cart;\n\nimpl Cart {\n    pub fn pay(&self) { self.billing.charge(); total(); }\n}\n\npub trait Billing { fn charge(&self); }\n\nimpl Billing for Cart {\n    fn charge(&self) { Receipt::print(); }\n}\n\npub fn total() -> u32 { 0 }\n";

        let declarations = Language::of("cart.rs").unwrap().declarations(source);

        assert_eq!(names(&declarations), vec!["Cart", "Billing", "total"]);
        assert_eq!(names(&declarations[0].members), vec!["pay", "charge"]);
        assert_eq!((declarations[0].line, declarations[0].last_line), (1, 1));
        assert!(declarations[0].used_names.contains("Billing"));
        assert_eq!(names(&declarations[1].members), vec!["charge"]);
        assert_eq!(
            declarations[0].members[0].called_names,
            BTreeSet::from(["charge".to_string(), "total".to_string()])
        );
    }

    #[test]
    fn rust_impl_blocks_of_a_type_declared_elsewhere_share_one_node_named_without_generics() {
        let source = "impl<T> Shop<T> {\n    fn sell(&self) {}\n}\n\nimpl Display for Shop<u8> {\n    fn fmt(&self) {}\n}\n\nfn open() {}\n";

        let declarations = Language::of("shop.rs").unwrap().declarations(source);

        assert_eq!(names(&declarations), vec!["open", "Shop"]);
        assert_eq!(names(&declarations[1].members), vec!["sell", "fmt"]);
    }
}
