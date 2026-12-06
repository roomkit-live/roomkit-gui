use crate::state::State;
use crate::theme::list_row;
use crate::view::{body, button, sheet};
use roomkit_tui::protocol::{Command, Question, QuestionAnswer};
use rune::{El, col, row};
use rune_kit::{Kit, TextInput};

pub(crate) fn question(s: &State, q: &Question, k: &Kit) -> El {
    let mut card = col().gap(10.0);
    for (i, item) in q.items.iter().enumerate() {
        card = card.child(body(&item.text));
        let Some((selected, other)) = s.dialogs.answers.get(i) else {
            continue;
        };
        for (j, option) in item.options.iter().enumerate() {
            let id = q.id.clone();
            let multi = item.multi_select;
            card = card.child(list_row(
                &option.label,
                &option.description,
                selected.contains(&j),
                k,
                move |s, _| {
                    if !s.session.question().is_some_and(|c| *c.id() == id) {
                        return;
                    }
                    if let Some((choices, _)) = s.dialogs.answers.get_mut(i)
                        && !choices.remove(&j)
                    {
                        if !multi {
                            choices.clear();
                        }
                        choices.insert(j);
                    }
                },
            ));
        }
        let id = q.id.clone();
        card = card.child(
            TextInput::new(other)
                .width(None)
                .label("Your answer")
                .placeholder("Your own words")
                .on_edit(move |s: &mut State| {
                    if s.session.question().is_some_and(|c| *c.id() == id)
                        && let Some((_, edit)) = s.dialogs.answers.get_mut(i)
                    {
                        return edit;
                    }
                    &mut s.dialogs.stale
                })
                .build(k)
                .key(format!("answer-{}-{i}", q.id.as_str())),
        );
    }
    let mut actions = row().gap(8.0);
    for (label, respond) in [("Decline", false), ("Answer", true)] {
        let id = q.id.clone();
        actions = actions.child(
            button(
                label,
                move |s| {
                    if s.closing
                        || !s.session.permissions().is_empty()
                        || s.dialogs.waiting_question.is_some()
                    {
                        return;
                    }
                    let Some(q) = s
                        .session
                        .question()
                        .map(|c| c.question())
                        .filter(|q| q.id == id)
                    else {
                        return;
                    };
                    let answers = respond.then(|| {
                        q.items
                            .iter()
                            .zip(&s.dialogs.answers)
                            .map(|(item, (choices, words))| {
                                let mut a = QuestionAnswer::new(
                                    choices
                                        .iter()
                                        .filter_map(|&i| {
                                            item.options.get(i).map(|o| o.label.clone())
                                        })
                                        .collect(),
                                );
                                if !words.text.trim().is_empty() {
                                    a = a.with_other(&words.text);
                                }
                                a
                            })
                            .collect::<Vec<_>>()
                    });
                    if answers.as_ref().is_some_and(|a| !q.answered_by(a)) {
                        s.session
                            .report_error("Answer each question before submitting.");
                        return;
                    }
                    s.dialogs.waiting_question = s.send(Command::AnswerQuestion {
                        question: id.clone(),
                        answers,
                    });
                },
                k,
            )
            .disabled(s.dialogs.waiting_question.is_some()),
        );
    }
    sheet("Question from the agent", None, card, actions)
}
