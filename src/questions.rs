use crate::{decisions, state::State, theme::*, view::body};
use roomkit_tui::protocol::{Command, Question, QuestionAnswer, QuestionOption};
use rune::{El, TextStyle, col, el, icon, row, text};
use rune_kit::{Kit, TextInput, glyphs};

fn option_row(option: &QuestionOption, multi: bool, selected: bool, k: &Kit) -> El {
    let mut mark = el()
        .size(17., 17.)
        .shrink_by(0.)
        .center()
        .radius(if multi { 4. } else { 9. })
        .border(1.5, if selected { *LIGHT } else { *MUTED });
    if selected {
        mark = if multi {
            mark.fill(*ACTIVE)
                .child(icon(&glyphs::CHECK, 14.).color(*LIGHT))
        } else {
            mark.child(el().size(9., 9.).radius(5.).fill(*LIGHT))
        };
    }
    let mut copy = col().grow(1.).min_w(0.).gap(4.).child(
        text(&option.label)
            .font(FontRole::Emphasis.or(TextStyle::new(15., 600.)))
            .color(if selected { *LIGHT } else { *INK })
            .wrap_anywhere(),
    );
    if !option.description.is_empty() {
        copy = copy.child(
            caption(&option.description)
                .font(FontRole::Caption.or(TextStyle::new(13., 400.).lh(18.)))
                .wrap_anywhere(),
        );
    }
    k.interactive(
        row()
            .w_full()
            .min_w(0.)
            .center_y()
            .gap(13.)
            .px(14.)
            .py(11.)
            .radius(9.)
            .border(1., if selected { *INDIGO } else { *LINE })
            .fill(if selected { *ACTIVE } else { *RAIL }),
    )
    .focusable(true)
    .role("button")
    .checked(selected)
    .label(&option.label)
    .description(&option.description)
    .child(mark.a11y_hidden())
    .child(copy.a11y_hidden())
}

fn answers(s: &State, q: &Question) -> Vec<QuestionAnswer> {
    q.items
        .iter()
        .zip(&s.dialogs.answers)
        .map(|(item, (choices, words))| {
            let mut a = QuestionAnswer::new(
                choices
                    .iter()
                    .filter_map(|&i| item.options.get(i).map(|o| o.label.clone()))
                    .collect(),
            );
            if !words.text.trim().is_empty() {
                a = a.with_other(&words.text);
            }
            a
        })
        .collect()
}

// Preserve the text and its order. When a question follows a statement,
// give that last sentence its own line and keep the context above it.
fn prompt_parts(value: &str) -> (&str, &str) {
    if value.trim_end().ends_with('?')
        && let Some((intro, ask)) = value.rsplit_once(". ")
        && !intro.contains('?')
        && ask.starts_with(char::is_uppercase)
        && ask.split_whitespace().count() > 1
    {
        (&value[..=intro.len()], ask)
    } else {
        ("", value)
    }
}

pub(crate) fn question(s: &State, q: &Question, k: &Kit) -> El {
    let mut card = col().gap(18.);
    let actor = s.session.actor_name(&q.actor);
    let waiting = s.dialogs.waiting_question.is_some();
    let mut completed = 0;
    for (i, item) in q.items.iter().enumerate() {
        let Some((selected, other)) = s.dialogs.answers.get(i) else {
            continue;
        };
        let multi = item.multi_select;
        let hint = (!item.options.is_empty()).then(|| {
            caption(if multi {
                "Multiple choice"
            } else {
                "Single choice"
            })
        });
        let header = if q.items.len() == 1 {
            format!("Question from {actor}")
        } else {
            format!("Question {} of {} · {actor}", i + 1, q.items.len())
        };
        if i > 0 {
            card = card.child(el().h(1.).w_full().fill(*LINE));
        }
        card = card.child(decisions::header(&crate::navigation::CHAT, &header, hint));
        let mut prompt = col().w_full().min_w(0.).gap(6.);
        if !item.header.trim().is_empty() && item.header != item.text {
            prompt = prompt.child(section_label(&item.header).color(*MUTED).wrap_anywhere());
        }
        let (intro, ask) = prompt_parts(&item.text);
        if !intro.is_empty() {
            prompt = prompt.child(
                body(intro)
                    .font(FontRole::Label.or(TextStyle::new(14., 400.).lh(20.)))
                    .color(*MUTED)
                    .wrap_anywhere(),
            );
        }
        let size = if ask.chars().count() > 96 { 17. } else { 21. };
        card = card.child(
            prompt.child(
                body(ask)
                    .font(FontRole::Title.or(TextStyle::new(size, 550.).lh(size + 7.)))
                    .wrap_anywhere(),
            ),
        );
        let mut choices = col().w_full().min_w(0.).gap(8.);
        for (j, option) in item.options.iter().enumerate() {
            let id = q.id.clone();
            choices = choices.child(
                option_row(option, multi, selected.contains(&j), k)
                    .key(format!("answer-{}-{i}-{j}", id.as_str()))
                    .disabled(waiting)
                    .on_press(move |s: &mut State| {
                        if s.closing
                            || !s.session.permissions().is_empty()
                            || s.dialogs.waiting_question.is_some()
                            || !s.session.question().is_some_and(|c| *c.id() == id)
                        {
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
                    }),
            );
        }
        if !item.options.is_empty() {
            card = card.child(choices);
        }
        if !selected.is_empty() || !other.text.trim().is_empty() {
            completed += 1;
        }
        let id = q.id.clone();
        card = card.child(
            TextInput::new(other)
                .width(None)
                .label("Your answer")
                .leading_icon(&crate::navigation::EDIT)
                .placeholder(if selected.is_empty() {
                    "Write your own answer…"
                } else {
                    "Add a detail (optional)…"
                })
                .on_edit(move |s: &mut State| {
                    if s.session.question().is_some_and(|c| *c.id() == id)
                        && let Some((_, edit)) = s.dialogs.answers.get_mut(i)
                    {
                        return edit;
                    }
                    &mut s.dialogs.stale
                })
                .build(k)
                .h(36.)
                .key(format!("answer-{}-{i}", q.id.as_str()))
                .disabled(waiting),
        );
    }
    let ready = completed == q.items.len();
    let mut actions = row().gap(10.).center_y().justify_end().flex_wrap();
    for (label, respond) in [("Decline", false), ("Answer", true)] {
        let id = q.id.clone();
        let mut button = decisions::action(label, respond);
        if respond {
            button = button.trailing(icon(&glyphs::ARROW_RIGHT, 15.).color(rune::Color::WHITE));
        }
        actions = actions.child(
            button
                .disabled(waiting || (respond && !ready))
                .on_press(move |s: &mut State| {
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
                    let answers = respond.then(|| answers(s, q));
                    if answers.as_ref().is_some_and(|a| !q.answered_by(a)) {
                        s.session
                            .report_error("Answer each question before submitting.");
                        return;
                    }
                    s.dialogs.waiting_question = s.send(Command::AnswerQuestion {
                        question: id.clone(),
                        answers,
                    });
                })
                .build(k),
        );
    }
    let footer = if q.items.len() > 1 {
        row()
            .gap(10.)
            .flex_wrap()
            .center_y()
            .justify_between()
            .child(caption(format!(
                "{completed} of {} answered",
                q.items.len()
            )))
            .child(actions)
    } else {
        actions
    };
    decisions::prompt(format!("question-{}", q.id.as_str()), card, footer, k)
}
