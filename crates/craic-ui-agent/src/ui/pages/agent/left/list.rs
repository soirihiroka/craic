impl AgentList {
    pub fn new(ctx: super::PageContext, chat: std::rc::Weak<super::AgentChat>) -> Rc<Self> {
        let list = gtk::ListBox::new();
        list.set_selection_mode(gtk::SelectionMode::Single);
        list.add_css_class("navigation-sidebar");

        let scroller = gtk::ScrolledWindow::builder()
            .hscrollbar_policy(gtk::PolicyType::Never)
            .vscrollbar_policy(gtk::PolicyType::Automatic)
            .vexpand(true)
            .child(&list)
            .build();

        let autoscroll_marker = gtk::DrawingArea::builder()
            .halign(gtk::Align::Fill)
            .valign(gtk::Align::Fill)
            .hexpand(true)
            .vexpand(true)
            .can_target(false)
            .build();
        let scroller_overlay = gtk::Overlay::builder().hexpand(true).vexpand(true).build();
        scroller_overlay.set_child(Some(&scroller));
        scroller_overlay.add_overlay(&autoscroll_marker);
        canvas_scroll::install_scrolled_window_middle_autoscroll(
            &scroller,
            &autoscroll_marker,
            canvas_scroll::AutoscrollAxes::Vertical,
            "agent_list",
        );

        let selected_provider = Rc::new(Cell::new(AgentLaunch::CodexCli));
        let initial_provider = selected_provider.get().terminal_provider();
        let provider_icon = gtk::Image::from_icon_name(initial_provider.session_icon_name());
        provider_icon.set_pixel_size(AGENT_ICON_PIXEL_SIZE);
        let provider_label = gtk::Label::new(Some(initial_provider.label()));
        let provider_content = gtk::Box::builder().spacing(6).build();
        provider_content.append(&provider_icon);
        provider_content.append(&provider_label);
        let provider_button = adw::SplitButton::builder()
            .child(&provider_content)
            .tooltip_text(format!("New {} chat", initial_provider.label()))
            .halign(gtk::Align::End)
            .valign(gtk::Align::Center)
            .build();
        let menu = gio::Menu::new();
        for launch in [
            AgentLaunch::CodexCli,
            AgentLaunch::Grok,
            AgentLaunch::OpenCode,
            AgentLaunch::Agy,
        ] {
            let provider = launch.terminal_provider();
            let item = gio::MenuItem::new(Some(provider.label()), None);
            item.set_icon(&gio::ThemedIcon::new(provider.session_icon_name()));
            item.set_action_and_target_value(
                Some("agent.provider"),
                Some(&provider.provider_id().to_variant()),
            );
            menu.append_item(&item);
        }
        let provider_action = gio::SimpleAction::new_stateful(
            "provider",
            Some(glib::VariantTy::STRING),
            &initial_provider.provider_id().to_variant(),
        );
        provider_action.connect_activate({
            let selected_provider = selected_provider.clone();
            let provider_button = provider_button.downgrade();
            move |action, target| {
                let Some(target) = target.and_then(|value| value.get::<String>()) else {
                    return;
                };
                let Some(launch) = [
                    AgentLaunch::CodexCli,
                    AgentLaunch::Grok,
                    AgentLaunch::OpenCode,
                    AgentLaunch::Agy,
                ]
                .into_iter()
                .find(|launch| launch.terminal_provider().provider_id() == target) else {
                    return;
                };
                selected_provider.set(launch);
                let provider = launch.terminal_provider();
                provider_icon.set_icon_name(Some(provider.session_icon_name()));
                provider_label.set_label(provider.label());
                action.set_state(&target.to_variant());
                if let Some(button) = provider_button.upgrade() {
                    button.set_tooltip_text(Some(&format!("New {} chat", provider.label())));
                }
            }
        });
        let actions = gio::SimpleActionGroup::new();
        actions.add_action(&provider_action);
        provider_button.insert_action_group("agent", Some(&actions));
        provider_button.set_menu_model(Some(&menu));

        let history_loading_label = gtk::Label::builder()
            .label("Loading history…")
            .xalign(0.0)
            .ellipsize(gtk::pango::EllipsizeMode::End)
            .build();
        let spinner = adw::Spinner::new();
        spinner.set_size_request(18, 18);
        let loading_status = gtk::Box::builder().spacing(6).build();
        loading_status.append(&spinner);
        loading_status.append(&history_loading_label);
        let error_status = gtk::Box::builder().spacing(6).build();
        let error_icon = gtk::Image::from_icon_name("dialog-warning-symbolic");
        error_icon.set_pixel_size(18);
        error_status.append(&error_icon);
        error_status.append(
            &gtk::Label::builder()
                .label("History unavailable")
                .xalign(0.0)
                .ellipsize(gtk::pango::EllipsizeMode::End)
                .build(),
        );
        let history_status = gtk::Stack::builder()
            .hexpand(true)
            .valign(gtk::Align::Center)
            .width_request(24)
            .build();
        history_status.add_named(
            &gtk::Box::new(gtk::Orientation::Horizontal, 0),
            Some("idle"),
        );
        history_status.add_named(&loading_status, Some("loading"));
        history_status.add_named(&error_status, Some("error"));
        history_status.set_visible_child_name("idle");
        let bottom_bar = gtk::Box::builder()
            .spacing(12)
            .margin_start(12)
            .margin_end(12)
            .margin_top(8)
            .margin_bottom(8)
            .build();
        let update_button = gtk::Button::builder()
            .label("Update")
            .tooltip_text("Update installed agent providers")
            .valign(gtk::Align::Center)
            .visible(false)
            .build();
        bottom_bar.append(&history_status);
        bottom_bar.append(&update_button);
        bottom_bar.append(&provider_button);

        let search_panel = SearchPanel::new("Search agents");
        search_panel.set_options_visible(false);
        search_panel.set_navigation_visible(false);
        let root = gtk::Box::builder()
            .orientation(gtk::Orientation::Vertical)
            .vexpand(true)
            .build();
        root.append(&search_panel.widget());
        root.append(&scroller_overlay);
        root.append(&bottom_bar);

        let agent_list = Rc::new(Self {
            root,
            ctx,
            chat,
            codex_history: Arc::new(Mutex::new(None)),
            history_status,
            history_loading_label,
            history_indicator_delay: Rc::new(RefCell::new(None)),
            history_loaded: Rc::new(Cell::new(false)),
            grok_history: Arc::new(Mutex::new(None)),
            provider_button,
            selected_provider,
            update_button,
            provider_updates: Rc::new(RefCell::new(Vec::new())),
            provider_updates_checking: Rc::new(Cell::new(false)),
            provider_updates_checked_at: Rc::new(Cell::new(None)),
            provider_updates_running: Rc::new(Cell::new(false)),
            provider_updates_generation: Rc::new(Cell::new(0)),
            search_panel,
            list,
            scroller,
            suppress_selection_callback: Rc::new(Cell::new(false)),
            selection_callback: Rc::new(RefCell::new(None)),
            context_action_callback: Rc::new(RefCell::new(None)),
            close_callback: Rc::new(RefCell::new(None)),
            active_sessions: Rc::new(RefCell::new(Vec::new())),
            workspace: Rc::new(RefCell::new(None)),
            native_history_enabled: Rc::new(Cell::new(true)),
            history_warnings: Rc::new(RefCell::new(Vec::new())),
            history_rows: Rc::new(RefCell::new(Vec::new())),
            search_query: Rc::new(RefCell::new(String::new())),
            selected_tags: Rc::new(RefCell::new(HashSet::new())),
            row_widgets: Rc::new(RefCell::new(HashMap::new())),
            row_states: Rc::new(RefCell::new(HashMap::new())),
            loaded_limit: Rc::new(Cell::new(HISTORY_PAGE_SIZE)),
            has_more: Rc::new(Cell::new(false)),
            loading: Rc::new(Cell::new(false)),
            active_context_menu: Rc::new(RefCell::new(None)),
        });
        agent_list.update_button.connect_clicked({
            let list = Rc::downgrade(&agent_list);
            move |_| {
                if let Some(list) = list.upgrade() {
                    list.update_providers();
                }
            }
        });
        agent_list.connect_search();
        agent_list
            .search_panel
            .set_key_capture_widget(&agent_list.root);
        agent_list.install_search_shortcuts(&agent_list.root);
        agent_list.install_search_shortcuts(&agent_list.list);
        agent_list.install_search_shortcuts(&agent_list.scroller);
        agent_list.install_search_shortcuts(&agent_list.provider_button);
        agent_list.connect_selection();
        agent_list.connect_context_menu();
        agent_list.connect_auto_paging();
        // Keep externally created provider conversations visible. The weak owner
        // stops polling when the page is released.
        let weak_list = Rc::downgrade(&agent_list);
        glib::timeout_add_local(Duration::from_secs(5), move || {
            let Some(list) = weak_list.upgrade() else {
                return glib::ControlFlow::Break;
            };
            if list.root.is_mapped() {
                list.reload_workspace_history();
                list.check_provider_updates(false);
            }
            glib::ControlFlow::Continue
        });
        agent_list
    }

    pub fn set_workspace_key(&self, workspace_key: String, target_root: String, is_local: bool) {
        self.native_history_enabled.set(is_local);
        let next = agent_history::workspace_for_system_path(workspace_key, target_root);
        if self
            .workspace
            .borrow()
            .as_ref()
            .is_some_and(|workspace| workspace.key() == next.key())
        {
            return;
        }

        log::info!(
            "agent history workspace changed key={} target_root={}",
            next.key(),
            next.repo_path().display()
        );
        self.workspace.replace(Some(next));
        self.provider_updates_generation
            .set(self.provider_updates_generation.get().wrapping_add(1));
        self.provider_updates.borrow_mut().clear();
        self.provider_updates_checked_at.set(None);
        self.update_button.set_visible(false);
        self.check_provider_updates(true);
        self.history_loaded.set(false);
        self.history_status.set_visible_child_name("idle");
        self.history_status.set_tooltip_text(None);
        self.history_warnings.borrow_mut().clear();
        self.search_panel.set_status("");
        if !is_local {
            log::info!("native provider history skipped for remote workspace");
        }
        self.loaded_limit.set(HISTORY_PAGE_SIZE);
        self.has_more.set(false);
        self.selected_tags.borrow_mut().clear();
        self.history_rows.borrow_mut().clear();
        self.search_panel.set_tags(Vec::new());
        self.apply_rows();
        let list = self.clone();
        glib::idle_add_local_once(move || list.reload_workspace_history());
    }

    pub fn install_search_shortcuts<W: IsA<gtk::Widget>>(&self, widget: &W) {
        self.search_panel.install_shortcuts(widget);
    }

    pub fn toggle_search(&self) {
        self.search_panel.toggle();
    }

    pub fn reload_history(&self) {
        if self.loading.replace(true) {
            return;
        }

        self.spawn_history_load(false);
    }

    pub fn reload_workspace_history(&self) {
        if self.loading.replace(true) {
            return;
        }

        self.spawn_history_load(true);
    }

    fn spawn_history_load(&self, load_tags: bool) {
        let Some(workspace) = self
            .workspace
            .borrow()
            .clone()
            .filter(|_| self.native_history_enabled.get())
        else {
            self.loading.set(false);
            if let Some(delay) = self.history_indicator_delay.borrow_mut().take() {
                delay.remove();
            }
            self.history_status.set_visible_child_name("idle");
            self.history_rows.borrow_mut().clear();
            self.has_more.set(false);
            self.apply_rows();
            return;
        };

        let live = self.chat.upgrade().map(|chat| chat.live_sessions()).unwrap_or_default();
        let workspace_key = workspace.key().to_string();
        let search_query = self.search_query.borrow().clone();
        let selected_tags = sorted_tags(&self.selected_tags.borrow());
        let loaded_limit = self.loaded_limit.get();
        let (sender, receiver) = mpsc::channel();
        let shell = self.ctx.shell();
        let workspace_ref = self.ctx.workspace_ref();
        let provider_kind = self.ctx.system_ref().provider_kind;
        let codex_history = self.codex_history.clone();
        let grok_history = self.grok_history.clone();
        self.history_loading_label
            .set_label(if self.history_loaded.get() {
                "Refreshing history…"
            } else {
                "Loading history…"
            });
        if let Some(delay) = self.history_indicator_delay.borrow_mut().take() {
            delay.remove();
        }
        if !self.history_loaded.get() {
            self.history_status.set_visible_child_name("loading");
        } else {
            let status = self.history_status.downgrade();
            let loading = self.loading.clone();
            let pending = self.history_indicator_delay.clone();
            let delay = glib::timeout_add_local_once(Duration::from_millis(750), move || {
                pending.borrow_mut().take();
                if loading.get()
                    && let Some(status) = status.upgrade()
                {
                    status.set_visible_child_name("loading");
                }
            });
            self.history_indicator_delay.replace(Some(delay));
        }

        thread::spawn({
            let workspace_key = workspace_key.clone();
            let search_query = search_query.clone();
            let selected_tags = selected_tags.clone();

            move || {
                let codex = (|| {
                    let mut reader = codex_history
                        .lock()
                        .map_err(|_| "Codex history worker lock failed".to_string())?;
                    if reader.is_none() {
                        let shell = shell
                            .as_deref()
                            .ok_or_else(|| "Shell access is unavailable".to_string())?;
                        if shell.which("codex")?.is_none() {
                            return Ok(None);
                        }
                        let config =
                            craic_agent::app_server::config(shell, &workspace_ref, provider_kind)?;
                        *reader = Some(agent_history::CodexHistoryReader::new(config)?);
                    }
                    Ok(reader.clone())
                })();
                let grok = (|| {
                    let mut reader = grok_history
                        .lock()
                        .map_err(|_| "Grok history worker lock failed".to_string())?;
                    if reader.is_none() {
                        let shell = shell
                            .as_deref()
                            .ok_or_else(|| "Shell access is unavailable".to_string())?;
                        let Some(grok) = shell.which("grok")? else {
                            return Ok(None);
                        };
                        let command = shell.fast_command(
                            &workspace_ref.root,
                            &grok,
                            &["agent".to_string(), "stdio".to_string()],
                        )?;
                        *reader = Some(agent_history::GrokHistoryReader::new(command)?);
                    }
                    Ok(reader.clone())
                })();
                let result = agent_history::list_native_sessions(
                    &workspace,
                    loaded_limit.saturating_add(1),
                    Some(&search_query),
                    &selected_tags,
                    &live,
                    codex.as_ref().map(Option::as_ref).map_err(Clone::clone),
                    grok.as_ref().map(Option::as_ref).map_err(Clone::clone),
                );
                let (rows, links, tags, warnings) = match result {
                    Ok(history) => (
                        Ok(history.rows),
                        history.links,
                        load_tags.then_some(history.tags),
                        history.warnings,
                    ),
                    Err(error) => (Err(error), HashMap::new(), None, Vec::new()),
                };
                let _ = sender.send(AgentHistoryLoad {
                    workspace_key,
                    search_query,
                    selected_tags,
                    loaded_limit,
                    links,
                    rows,
                    tags,
                    warnings,
                });
            }
        });

        let agent_list = self.clone();
        glib::timeout_add_local(Duration::from_millis(50), move || {
            match receiver.try_recv() {
                Ok(load) => {
                    agent_list.finish_history_load(load);
                    glib::ControlFlow::Break
                }
                Err(TryRecvError::Empty) => glib::ControlFlow::Continue,
                Err(TryRecvError::Disconnected) => {
                    agent_list.loading.set(false);
                    log::warn!("agent history load worker disconnected");
                    if let Some(delay) = agent_list.history_indicator_delay.borrow_mut().take() {
                        delay.remove();
                    }
                    agent_list.history_status.set_visible_child_name("error");
                    agent_list
                        .history_status
                        .set_tooltip_text(Some("Could not load history"));
                    glib::ControlFlow::Break
                }
            }
        });
    }

    fn finish_history_load(&self, load: AgentHistoryLoad) {
        self.loading.set(false);
        if let Some(delay) = self.history_indicator_delay.borrow_mut().take() {
            delay.remove();
        }
        if !self.history_load_matches(&load) {
            log::debug!(
                "discarding stale agent history load workspace={} query_len={} tags={} limit={}",
                load.workspace_key,
                load.search_query.len(),
                load.selected_tags.len(),
                load.loaded_limit
            );
            if self.workspace.borrow().is_some() {
                self.reload_workspace_history();
            }
            return;
        }

        let mut warnings = load.warnings;
        if let Err(error) = &load.rows {
            warnings.push(format!("Agent history: {error}"));
        }
        if *self.history_warnings.borrow() != warnings {
            for warning in &warnings {
                log::warn!("{warning}");
            }
            self.search_panel.set_status(if warnings.is_empty() {
                ""
            } else {
                "History partially unavailable"
            });
            self.history_warnings.replace(warnings);
        }
        let warning_text = self.history_warnings.borrow().join("\n");
        self.history_status
            .set_visible_child_name(if warning_text.is_empty() {
                "idle"
            } else {
                "error"
            });
        self.history_status
            .set_tooltip_text((!warning_text.is_empty()).then_some(warning_text.as_str()));
        if let Some(tags) = load.tags {
            self.apply_tags(tags);
        }

        match load.rows {
            Ok(mut rows) => {
                self.history_loaded.set(true);
                let has_more = rows.len() > load.loaded_limit;
                if has_more {
                    rows.truncate(load.loaded_limit);
                }
                self.has_more.set(has_more);
                if let Some(chat) = self.chat.upgrade() {
                    let mut links = load.links;
                    chat.apply_history_links(&mut links);
                    for active in self.active_sessions.borrow_mut().iter_mut() {
                        if let Some(row) = links.get(&active.session_id) {
                            active.local_history_id = Some(row.id);
                            active.title.clone_from(&row.title);
                            active.last_seen_at_ms = row.last_seen_at_ms;
                        }
                    }
                }
                self.history_rows.replace(rows);
                self.apply_rows();
            }
            Err(_) => {
                self.has_more.set(false);
                self.apply_rows();
            }
        }
    }

    fn history_load_matches(&self, load: &AgentHistoryLoad) -> bool {
        self.workspace
            .borrow()
            .as_ref()
            .is_some_and(|workspace| workspace.key() == load.workspace_key)
            && *self.search_query.borrow() == load.search_query
            && sorted_tags(&self.selected_tags.borrow()) == load.selected_tags
            && self.loaded_limit.get() == load.loaded_limit
    }

    pub fn connect_new_chat<F>(&self, callback: F)
    where
        F: Fn(AgentLaunch) + 'static,
    {
        let selected_provider = self.selected_provider.clone();
        self.provider_button
            .connect_clicked(move |_| callback(selected_provider.get()));
    }

    pub fn add_session_row(
        &self,
        session_id: u64,
        provider: &'static dyn AgentProvider,
        title: &str,
        local_history_id: Option<i64>,
        state: AgentSessionState,
    ) {
        let last_seen_at_ms = self.active_session_last_seen_at_ms(local_history_id);
        let mut active_sessions = self.active_sessions.borrow_mut();
        if let Some(session) = active_sessions
            .iter_mut()
            .find(|session| session.session_id == session_id)
        {
            session.provider = provider;
            session.title = title.to_string();
            session.local_history_id = local_history_id;
            if local_history_id.is_some() {
                session.last_seen_at_ms = last_seen_at_ms;
            }
            session.state = state;
            drop(active_sessions);
            self.apply_rows();
            return;
        }

        if let Some(local_id) = local_history_id {
            log::debug!(
                "agent list restored row placed by history timestamp session_id={} local_id={} last_seen_at_ms={}",
                session_id,
                local_id,
                last_seen_at_ms
            );
        }

        active_sessions.insert(
            0,
            ActiveSessionInfo {
                session_id,
                provider,
                title: title.to_string(),
                local_history_id,
                state,
                usage: None,
                last_seen_at_ms,
            },
        );
        drop(active_sessions);
        self.apply_rows();
        self.select_session(session_id);
    }

    pub fn select_session(&self, session_id: u64) {
        if let Some(row) = row_for_identity(&self.list, RowIdentity::Active(session_id)) {
            self.select_row_without_callback(&row);
        }
    }

    pub fn connect_selected<F>(&self, callback: F)
    where
        F: Fn(AgentListSelection) + 'static,
    {
        self.selection_callback.replace(Some(Rc::new(callback)));
    }

    pub fn connect_context_action<F>(&self, callback: F)
    where
        F: Fn(AgentListContextAction) + 'static,
    {
        self.context_action_callback
            .replace(Some(Rc::new(callback)));
    }

    pub fn connect_close_requested<F>(&self, callback: F)
    where
        F: Fn(u64) + 'static,
    {
        self.close_callback.replace(Some(Rc::new(callback)));
    }

    pub fn remove_session(&self, session_id: u64) -> bool {
        let before = self.active_sessions.borrow().len();
        self.active_sessions
            .borrow_mut()
            .retain(|session| session.session_id != session_id);
        self.apply_rows();
        before != self.active_sessions.borrow().len()
    }

    pub fn update_title(&self, session_id: u64, title: &str) {
        let mut changed = false;
        if let Some(session) = self
            .active_sessions
            .borrow_mut()
            .iter_mut()
            .find(|session| session.session_id == session_id)
        {
            if session.title == title {
                return;
            }
            session.title = title.to_string();
            if session.local_history_id.is_none() {
                session.last_seen_at_ms = agent_history::unix_now_ms();
            }
            changed = true;
        }
        if changed {
            self.apply_rows();
        }
    }

    pub fn set_session_state(
        &self,
        session_id: u64,
        provider: &'static dyn AgentProvider,
        state: AgentSessionState,
    ) -> bool {
        let mut changed = false;
        if let Some(session) = self
            .active_sessions
            .borrow_mut()
            .iter_mut()
            .find(|session| session.session_id == session_id)
        {
            if session.provider.provider_id() != provider.provider_id() || session.state != state {
                session.provider = provider;
                session.state = state;
                if !matches!(state, AgentSessionState::Active(_)) {
                    session.usage = None;
                }
                changed = true;
            }
        }
        if changed {
            self.apply_rows();
        }
        changed
    }

    pub fn set_resource_usage(&self, session_id: u64, usage: Option<AgentResourceUsage>) {
        let mut changed = false;
        if let Some(session) = self
            .active_sessions
            .borrow_mut()
            .iter_mut()
            .find(|session| session.session_id == session_id)
        {
            if session.usage == usage {
                return;
            }
            session.usage = usage;
            changed = true;
        }
        if changed {
            self.apply_rows();
        }
    }

    fn connect_selection(&self) {
        self.list.connect_row_selected({
            let suppress_selection_callback = self.suppress_selection_callback.clone();
            let selection_callback = self.selection_callback.clone();
            let history_rows = self.history_rows.clone();
            let list = self.list.clone();

            move |_, row| {
                if suppress_selection_callback.get() {
                    return;
                }
                let Some(row) = row else {
                    return;
                };
                match row_identity(row) {
                    Some(RowIdentity::Active(session_id)) => {
                        if let Some(ref cb) = *selection_callback.borrow() {
                            cb(AgentListSelection::Active(session_id));
                        }
                    }
                    Some(RowIdentity::History(local_id)) => {
                        let restorable = history_rows
                            .borrow()
                            .iter()
                            .find(|row| row.id == local_id)
                            .is_some_and(|row| row.restore_state.is_restorable());
                        if restorable {
                            if let Some(ref cb) = *selection_callback.borrow() {
                                cb(AgentListSelection::History(local_id));
                            }
                        } else {
                            log::info!(
                                "agent history inactive row selected but not restorable local_id={}",
                                local_id
                            );
                            list.unselect_row(row);
                        }
                    }
                    Some(RowIdentity::Header) | None => {
                        list.unselect_row(row);
                    }
                }
            }
        });
    }

    fn connect_search(&self) {
        self.search_panel.connect_query_changed({
            let agent_list = self.clone();

            move |query| {
                agent_list.update_search_query(query.trim().to_string());
            }
        });

        self.search_panel.connect_closed({
            let agent_list = self.clone();

            move || {
                agent_list.clear_search_filters();
            }
        });

        self.search_panel.connect_tag_toggled({
            let agent_list = self.clone();

            move |tag, active| agent_list.update_selected_tag(tag, active)
        });
    }

    fn update_search_query(&self, query: String) {
        let query = normalize_search_query(&query);
        if *self.search_query.borrow() == query {
            return;
        }

        self.search_query.replace(query.clone());
        self.loaded_limit.set(HISTORY_PAGE_SIZE);
        self.has_more.set(false);
        log::debug!(
            "agent list search updated query_len={} history_limit={}",
            query.len(),
            self.loaded_limit.get()
        );
        self.reload_history();
    }

    fn update_selected_tag(&self, tag: String, active: bool) {
        let changed = if active {
            self.selected_tags.borrow_mut().insert(tag.clone())
        } else {
            self.selected_tags.borrow_mut().remove(&tag)
        };
        if !changed {
            return;
        }

        let selected = sorted_tags(&self.selected_tags.borrow());
        log::debug!(
            "agent list tag filter updated count={} tags={:?}",
            selected.len(),
            selected
        );
        self.loaded_limit.set(HISTORY_PAGE_SIZE);
        self.has_more.set(false);
        self.reload_workspace_history();
    }

    fn clear_search_filters(&self) {
        let query_changed = !self.search_query.borrow().is_empty();
        let tags_changed = !self.selected_tags.borrow().is_empty();
        if !query_changed && !tags_changed {
            return;
        }

        self.search_query.replace(String::new());
        self.selected_tags.borrow_mut().clear();
        self.loaded_limit.set(HISTORY_PAGE_SIZE);
        self.has_more.set(false);
        log::debug!(
            "agent list search cleared query_changed={} tag_count=0",
            query_changed
        );
        self.reload_workspace_history();
    }

    fn connect_context_menu(&self) {
        let click = gtk::GestureClick::builder().button(0).build();
        click.set_propagation_phase(gtk::PropagationPhase::Capture);
        click.connect_pressed({
            let agent_list = self.clone();

            move |gesture, _, x, y| {
                if gesture.current_button() != 3 {
                    return;
                }

                let Some(row) = agent_list.list.row_at_y(y as i32) else {
                    return;
                };
                let Some(target) = agent_list.context_target_for_row(&row) else {
                    log::debug!("agent session context menu skipped for row without history id");
                    return;
                };

                agent_list.select_row_without_callback(&row);
                show_agent_session_context_menu(&agent_list, target, x, y);
                gesture.set_state(gtk::EventSequenceState::Claimed);
            }
        });
        self.list.add_controller(click);
    }

    fn connect_auto_paging(&self) {
        self.scroller.connect_edge_reached({
            let agent_list = self.clone();

            move |_, position| {
                if position == gtk::PositionType::Bottom {
                    agent_list.load_more_history();
                }
            }
        });

        self.scroller.vadjustment().connect_value_changed({
            let agent_list = self.clone();

            move |adjustment| {
                if adjustment_is_near_bottom(adjustment) {
                    agent_list.load_more_history();
                }
            }
        });
    }

    fn load_more_history(&self) {
        if self.loading.get() || !self.has_more.get() {
            return;
        }
        self.loaded_limit
            .set(self.loaded_limit.get().saturating_add(HISTORY_PAGE_SIZE));
        self.reload_history();
    }

    fn apply_tags(&self, tags: Vec<WorkspaceTag>) {
        let selected_tags = self.selected_tags.borrow();
        let tags = tags
            .into_iter()
            .map(|workspace_tag| SearchTag {
                active: selected_tags.contains(&workspace_tag.tag),
                id: workspace_tag.tag.clone(),
                label: workspace_tag.tag,
                count: Some(workspace_tag.session_count),
            })
            .collect::<Vec<_>>();
        self.search_panel.set_tags(tags);
    }

    fn apply_rows(&self) {
        let selected = self.list.selected_row().and_then(|row| row_identity(&row));
        let search_query = self.search_query.borrow().clone();
        let tag_filter_active = !self.selected_tags.borrow().is_empty();
        let history_filter_active = tag_filter_active || !search_query.is_empty();

        let close_callback_holder = self.close_callback.clone();
        let close_cb = Rc::new(move |sid| {
            if let Some(ref cb) = *close_callback_holder.borrow() {
                cb(sid);
            }
        });

        let active_sessions = self.active_sessions.borrow().clone();
        let history_rows = self.history_rows.borrow();
        let mut elements = Vec::new();
        let mut pinned_active_sessions = active_sessions
            .iter()
            .filter(|session| session.local_history_id.is_none())
            .filter(|_| !tag_filter_active)
            .filter(|session| agent_title_matches_query(&session.title, &search_query))
            .collect::<Vec<_>>();
        pinned_active_sessions.sort_by(|left, right| {
            right
                .last_seen_at_ms
                .cmp(&left.last_seen_at_ms)
                .then_with(|| right.session_id.cmp(&left.session_id))
        });
        for session in pinned_active_sessions {
            elements.push((
                AgentRowKey::Active(session.session_id),
                active_row_render_state(session),
            ));
        }

        let active_keys = active_history_keys(&active_sessions);
        let mut current_group = String::new();
        let mut timeline_rows = active_sessions
            .iter()
            .filter(|session| session.local_history_id.is_some())
            .filter(|_| !history_filter_active)
            .filter(|session| agent_title_matches_query(&session.title, &search_query))
            .map(TimelineRow::Active)
            .collect::<Vec<_>>();
        for row in history_rows.iter() {
            if !history_filter_active && (active_keys.contains(&format!("id:{}", row.id))) {
                continue;
            }
            timeline_rows.push(TimelineRow::History(row));
        }

        timeline_rows.sort_by(|left, right| {
            right
                .last_seen_at_ms()
                .cmp(&left.last_seen_at_ms())
                .then_with(|| right.identity_order().cmp(&left.identity_order()))
        });

        for row in timeline_rows {
            let group = history_group_label(row.last_seen_at_ms());
            if group != current_group {
                current_group = group.clone();
                elements.push((
                    AgentRowKey::Header(group.clone()),
                    AgentRowRenderState::Header { label: group },
                ));
            }
            match row {
                TimelineRow::Active(session) => {
                    elements.push((
                        AgentRowKey::Active(session.session_id),
                        active_row_render_state(session),
                    ));
                }
                TimelineRow::History(row) => {
                    elements.push((AgentRowKey::History(row.id), history_row_render_state(row)));
                }
            }
        }

        self.apply_row_commands(elements, close_cb);

        if let Some(selected) = selected.and_then(|identity| row_for_identity(&self.list, identity))
        {
            self.select_row_without_callback(&selected);
        }
    }

    fn apply_row_commands(
        &self,
        rows: Vec<(AgentRowKey, AgentRowRenderState)>,
        close_callback: Rc<dyn Fn(u64)>,
    ) {
        let desired = rows.iter().map(|(key, _)| key).collect::<HashSet<_>>();
        let removed = self
            .row_widgets
            .borrow()
            .keys()
            .filter(|key| !desired.contains(key))
            .cloned()
            .collect::<Vec<_>>();
        for key in removed {
            if let Some(row) = self.row_widgets.borrow_mut().remove(&key) {
                self.list.remove(&row);
            }
            self.row_states.borrow_mut().remove(&key);
        }

        for (index, (key, state)) in rows.into_iter().enumerate() {
            let existing = { self.row_widgets.borrow().get(&key).cloned() };
            let row = match existing {
                Some(row) => {
                    if self.row_states.borrow().get(&key) != Some(&state) {
                        update_agent_row(row.upcast_ref(), &state, close_callback.clone());
                    }
                    row
                }
                None => agent_row(&state, close_callback.clone()),
            };
            self.row_states.borrow_mut().insert(key.clone(), state);
            self.row_widgets.borrow_mut().insert(key, row.clone());
            if row.index() != index as i32 {
                if row.parent().is_some() {
                    self.list.remove(&row);
                }
                self.list.insert(&row, index as i32);
            }
        }
    }

    fn select_row_without_callback(&self, row: &gtk::ListBoxRow) {
        self.suppress_selection_callback.set(true);
        self.list.select_row(Some(row));
        self.suppress_selection_callback.set(false);
    }

    fn active_session_last_seen_at_ms(&self, local_history_id: Option<i64>) -> i64 {
        let Some(local_id) = local_history_id else {
            return agent_history::unix_now_ms();
        };

        if let Some(last_seen_at_ms) = self
            .history_rows
            .borrow()
            .iter()
            .find(|row| row.id == local_id)
            .map(|row| row.last_seen_at_ms)
        {
            return last_seen_at_ms;
        }

        match agent_history::lookup_session(local_id) {
            Ok(Some(row)) => row.last_seen_at_ms,
            Ok(None) => {
                log::warn!(
                    "agent list could not find restored history timestamp local_id={}",
                    local_id
                );
                agent_history::unix_now_ms()
            }
            Err(err) => {
                log::warn!(
                    "agent list failed to load restored history timestamp local_id={} error={}",
                    local_id,
                    err
                );
                agent_history::unix_now_ms()
            }
        }
    }

    fn context_target_for_row(&self, row: &gtk::ListBoxRow) -> Option<AgentListContextTarget> {
        match row_identity(row)? {
            RowIdentity::History(local_id) => self
                .history_rows
                .borrow()
                .iter()
                .find(|history| history.id == local_id)
                .map(|history| AgentListContextTarget {
                    session_id: None,
                    local_id: Some(local_id),
                    loaded: false,
                    has_summary: history.task_description.is_some(),
                    can_summarize: true,
                }),
            RowIdentity::Active(session_id) => self
                .active_sessions
                .borrow()
                .iter()
                .find(|session| session.session_id == session_id)
                .map(|session| AgentListContextTarget {
                    session_id: Some(session.session_id),
                    local_id: session.local_history_id,
                    loaded: true,
                    has_summary: session
                        .local_history_id
                        .is_some_and(|local_id| self.history_row_has_summary(local_id)),
                    can_summarize: session.local_history_id.is_some(),
                }),
            RowIdentity::Header => None,
        }
    }

    fn history_row_has_summary(&self, local_id: i64) -> bool {
        self.history_rows
            .borrow()
            .iter()
            .find(|row| row.id == local_id)
            .is_some_and(|row| row.task_description.is_some())
    }
}
