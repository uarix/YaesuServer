use super::*;
pub(super) fn names(p: &Panel, u: &accounts::Users) {
    p.set_action(0);
    p.set_names(model(u.keys().map(|s| s.as_str().into()).collect()));
    p.set_user("".into());
    p.set_pass("".into());
    p.set_error("".into());
}
pub(super) fn bind(p: &Panel, users: &Rc<std::cell::RefCell<accounts::Users>>) {
    names(&p, &users.borrow());
    let list = users.clone();
    let weak = p.as_weak();
    p.on_account(move |update| {
        if let Some(p) = weak.upgrade() {
            let name = p.get_user().to_string();
            if list.borrow().contains_key(&name) != update {
                p.set_error(tr(if update { 44 } else { 43 }).into());
                return;
            }
            match accounts::hash(&name, &p.get_pass()) {
                Ok(hash) => {
                    list.borrow_mut().insert(name, hash);
                    names(&p, &list.borrow());
                    p.set_pending(true);
                }
                Err(msg) => p.set_error(msg.into()),
            }
        }
    });
    let list = users.clone();
    let weak = p.as_weak();
    p.on_remove(move |name| {
        if let Some(p) = weak.upgrade() {
            if list.borrow().len() <= 1 {
                p.set_error(tr(63).into());
                return;
            }
            list.borrow_mut().remove(name.as_str());
            p.set_pending(true);
            names(&p, &list.borrow())
        }
    });
}
