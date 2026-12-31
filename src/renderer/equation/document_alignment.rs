//! Hancom's program selects the alignment of equations one time, when it opens a document.

use crate::model::control::{Control, Equation};
use crate::model::document::Document;
use crate::model::identity::walk::{walk, walk_ref, Node, RefNode};

/// If a document contains a MATRIX without a body, each row of an EQALIGN starts at its own place.
/// In all other documents, the `&` signs of the rows are below each other. This comes from prints
/// of Hancom's program: one document of 6 pages with five different last equations.
///
/// Returns the sections with an equation that looks different now.
pub(crate) fn prepare(document: &mut Document) -> Vec<usize> {
    let mut has_incomplete_matrix = false;
    let mut uses_alignment = false;
    for section in &document.sections {
        let mut collect = |node: RefNode<'_>| {
            if let RefNode::Control(Control::Equation(equation)) = node {
                if is_current_equation(equation) {
                    has_incomplete_matrix |= !has_incomplete_matrix
                        && super::document_script::has_matrix_without_body(equation);
                    uses_alignment |= super::document_script::contains_command_candidate(
                        &equation.script,
                        b"EQALIGN",
                    );
                }
            }
            Ok(())
        };
        walk_ref(
            &section.paragraphs,
            &crate::storage::Unbounded,
            &mut collect,
        )
        .unwrap();
        for master in &section.section_def.master_pages {
            walk_ref(&master.paragraphs, &crate::storage::Unbounded, &mut collect).unwrap();
        }
    }
    let mut sections = Vec::new();
    if !uses_alignment {
        return sections;
    }
    for (index, section) in document.sections.iter_mut().enumerate() {
        let mut changed = false;
        let mut apply = |node: &mut Node<'_>| {
            if let Node::Control(Control::Equation(equation)) = node {
                let independent = has_incomplete_matrix
                    && is_current_equation(equation)
                    && super::document_script::contains_command_candidate(
                        &equation.script,
                        b"EQALIGN",
                    );
                changed |= equation.align_equation_rows_independently != independent;
                equation.align_equation_rows_independently = independent;
            }
            Ok(())
        };
        walk(&mut section.paragraphs, &mut apply).expect("the function changes no node");
        for master in &mut section.section_def.master_pages {
            walk(&mut master.paragraphs, &mut apply).expect("the function changes no node");
        }
        if changed {
            sections.push(index);
        }
    }
    sections
}

fn is_current_equation(equation: &Equation) -> bool {
    equation.uses_hyhwpeq_font() && !equation.uses_legacy_display()
}
