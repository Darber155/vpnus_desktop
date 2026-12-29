use super::*;
#[cfg(feature = "ui-test")]
use std::path::PathBuf;
impl Ui {
    pub fn test_shot(&mut self, shot: window::Screenshot) -> Work {
        let b = &shot.rgba;
        if b.len() < 100 || !b.as_chunks::<4>().0.iter().any(|p| p[1] > 120) {
            eprintln!("blank frame: {:?} {}", shot.size, b.len());
            std::process::exit(5)
        }
        #[cfg(feature = "ui-test")]
        if let Some(dir) = std::env::var_os("VPNUS_SHOTS") {
            return self.scenario(PathBuf::from(dir), shot);
        }
        iced::exit()
    }
    #[cfg(feature = "ui-test")]
    fn scenario(&mut self, dir: PathBuf, shot: window::Screenshot) -> Work {
        let names = [
            "empty",
            "home",
            "ping",
            "session",
            "servers",
            "apps",
            "settings",
            "network",
            "core",
            "logs",
            "subscribe",
            "small",
            "resources",
            "confirm",
            "download",
            "about",
            "update",
            "offline",
            "loading",
            "transition",
            "connected",
        ];
        let file = fs::File::create(dir.join(format!("{}.png", names[self.test_step]))).unwrap();
        let mut enc = png::Encoder::new(file, shot.size.width, shot.size.height);
        enc.set_color(png::ColorType::Rgba);
        enc.set_depth(png::BitDepth::Eight);
        enc.write_header()
            .unwrap()
            .write_image_data(&shot.rgba)
            .unwrap();
        self.test_step += 1;
        self.capturing = false;
        let old = self.clock - Duration::from_secs(3);
        match self.test_step {
            1 => {
                let mut cfg = json!(vpnus::Settings::default());
                cfg["mode"] = json!("perApp");
                cfg["selectedNode"] = json!("n-1");
                cfg["subscriptionUrl"] = json!("https://demo.invalid/list");
                self.apps=["Discord","Firefox","Telegram","Brave","Figma","OBS Studio","Signal","Slack","Steam","Zoom"].iter().enumerate().map(|(i,name)|json!({"name":name,"path":format!(r"C:\Apps\{name}\{name}.exe"),"running":i%3!=1})).collect();
                cfg["selectedApps"] = json!(&self.apps[..3]);
                let nodes=["Франкфурт","Амстердам","Лондон","Париж","Варшава","Хельсинки","Стокгольм","Токио"].iter().enumerate().map(|(i,name)|json!({"tag":format!("n-{i}"),"name":name,"type":if i%2==1{"vless"}else{"trojan"},"server":format!("server-{i}.example.org"),"serverPort":443})).collect::<Vec<_>>();
                let mut r = 105_u64;
                let mut rand = || {
                    r = r * 16807 % 2147483647;
                    r as f64 / 2147483647.
                };
                let traffic = (0..90)
                    .map(|i| {
                        let v = |t: f64| ((i as f64 - t) / 3.).powi(2);
                        let z = 1.5
                            + 11. * (-v(8.)).exp()
                            + 6. * (-v(25.)).exp()
                            + 12. * (-v(47.)).exp()
                            + 8. * (-v(72.)).exp()
                            + 9. * (-v(90.)).exp();
                        [
                            (z * 1e6 + rand() * 1.5e6) as u64,
                            (z * 1.1e5 + rand() * 1e6) as u64,
                        ]
                    })
                    .collect::<Vec<_>>();
                let delays = (0..30)
                    .map(|i| (i != 8).then_some((30. + rand() * 22.) as u64))
                    .collect::<Vec<_>>();
                self.sync(json!({"profile":{"settings":cfg,"nodes":nodes,"updated":vpnus::now()-1800},"status":{"running":true,"core":true,"service":true,"canTun":true,"version":"1.14.2","stats":{"traffic":traffic,"delays":delays,"seconds":4722,"rx":13002342,"tx":1920032,"ping":42,"avg":45,"loss":3,"download":358000000,"upload":12000000,"active":16}}}));
                self.conn_time = old;
                self.last_sample = old;
                self.st["filterInstalled"] = json!(true);
                self.st["appFilter"] = json!(true);
                self.st["noTun"] = json!(true);
            }
            2 => self.chart = 1,
            3 => self.chart = 2,
            4 => self.page = 1,
            5 => self.page = 2,
            6 => self.page = 3,
            7 => self.tab = 1,
            8 => self.tab = 2,
            9 => {
                self.page = 4;
                self.logs =
                    vec![json!({"level":"info","text":"Профиль сохранён","time":vpnus::now()})];
            }
            10 => {
                self.page = 1;
                return self.action("subscribe");
            }
            11 => {
                self.page = 0;
                self.modal = None;
                self.chart = 0;
                return window::resize(self.id, Size::new(780., 570.));
            }
            12 => {
                self.page = 2;
                let _ = self.update(M::Set("mode", json!("selective")));
                assert!(self.dirty);
            }
            13 => {
                let _ = self.update(M::Page(3));
                assert!(matches!(self.modal, Some(Modal::Ask("go3", ..))));
                self.modal_time = old;
            }
            14 => {
                let _ = self.update(M::Accept);
                assert!(!self.dirty);
                assert_eq!(self.page, 3);
                self.tab = 2;
                self.page_time = old;
                self.busy = Some("core");
                let _ = self.reply("coreProgress", Ok(json!(37)));
            }
            15 => {
                let _ = self.reply("core", Err("Загрузка отменена".into()));
                self.toast = None;
                self.tab = 3;
            }
            16 => {
                let _ = self.reply("updates", Ok(json!({"available":"2.2.0","portable":false})));
                assert!(matches!(self.modal, Some(Modal::Ask("installUpdate", ..))));
                self.modal_time = old;
            }
            17 => {
                let _ = self.update(M::Dismiss);
                self.page = 0;
                self.st["running"] = json!(false);
                self.st["appFilter"] = json!(false);
                self.st["stats"] = Value::Null;
                self.previous = 0.;
                self.conn_time = old;
            }
            18 => {
                let _ = self.update(M::Toggle);
                assert_eq!(self.busy, Some("connect"));
            }
            19 => {
                self.busy = None;
                let mut status = self.st.clone();
                status["running"] = json!(true);
                status["appFilter"] = json!(true);
                self.set_status(status);
                self.conn_time = self.clock - Duration::from_millis(250);
                assert!(self.power() > 0.4 && self.power() < 0.6);
            }
            20 => {
                self.conn_time = old;
                assert_eq!(self.power(), 1.);
            }
            _ => return iced::exit(),
        }
        Task::none()
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn fixture() -> Ui {
        let session = native::session(true).unwrap().unwrap();
        let data = native::handle(session.local.clone(), &json!({"cmd":"state"}), true).unwrap();
        let (mut ui, _) = Ui::open(session);
        ui.sync(data);
        ui
    }
    #[test]
    fn isolated_start_and_subscription() {
        let mut ui = fixture();
        assert!(native::icon().is_some());
        assert!(ui.connected && !ui.running());
        let _ = ui.update(M::Toggle);
        assert!(matches!(ui.modal, Some(Modal::Subscription)));
        let _ = ui.update(M::Act("import"));
        assert!(!ui.form_error.is_empty());
        let _ = ui.update(M::Input("url", "https://example.invalid/profile".into()));
        let _ = ui.update(M::Dismiss);
        assert!(ui.url.is_empty() && ui.form_error.is_empty() && ui.modal.is_none());
        assert!(native::handle(ui.session.local.clone(), &json!({"cmd":"connect"}), true).is_err());
    }
    #[test]
    fn app_paths_and_unsaved_settings() {
        let mut ui = fixture();
        let _ = ui.update(M::Add(vec![
            json!({"name":"A","path":"C:\\App.exe"}),
            json!({"name":"a","path":"C:\\APP.EXE"}),
        ]));
        assert_eq!(list(&ui.draft["selectedApps"]).len(), 1);
        assert_eq!(ui.page, 2);
        let _ = ui.update(M::App("c:\\app.exe".into()));
        assert!(list(&ui.draft["selectedApps"]).is_empty());
        let _ = ui.update(M::Page(3));
        assert!(ui.dirty && ui.modal.is_some());
        let _ = ui.update(M::Accept);
        assert_eq!(ui.page, 3);
        assert!(!ui.dirty);
        let _ = ui.update(M::Input("clashApiPort", "a".into()));
        let _ = ui.update(M::Act("save"));
        assert!(ui.toast.as_ref().unwrap().1 && ui.busy.is_none());
        let _ = ui.update(M::Input("clashApiPort", "9172".into()));
        let _ = ui.update(M::Act("save"));
        assert_eq!(ui.busy, Some("save"));
    }
    #[test]
    fn background_updates_do_not_interrupt_or_change_confirmations() {
        let mut ui = fixture();
        let _ = ui.reply("backgroundUpdate", Ok(json!({"available":"2.2.0"})));
        assert_eq!(ui.next_version, "2.2.0");
        assert!(ui.modal.is_none() && ui.busy.is_none() && ui.toast.is_none());
        let _ = ui.reply("updates", Ok(json!({"available":"2.2.0","portable":false})));
        assert!(matches!(ui.modal, Some(Modal::Ask("installUpdate", ..))));
        let _ = ui.reply("backgroundUpdate", Ok(json!({"available":"2.3.0"})));
        assert_eq!(ui.next_version, "2.2.0");
        let _ = ui.update(M::Dismiss);
        let _ = ui.reply("backgroundUpdate", Err("offline".into()));
        assert!(ui.toast.is_none() && ui.modal.is_none());
    }
    #[test]
    fn filter_install_requires_confirmation_only_for_selected_apps() {
        let mut ui = fixture();
        ui.st["core"] = json!(true);
        ui.st["canTun"] = json!(true);
        ui.st["filterInstalled"] = json!(false);
        ui.profile["nodes"] = json!([{"tag":"fixture"}]);
        ui.draft["mode"] = json!("perApp");
        ui.draft["appSplit"] = json!("onlySelected");
        assert!(!ui.needs_filter());
        ui.draft["selectedApps"] = json!([{"path":r"C:\Test.exe"}]);
        let _ = ui.update(M::Toggle);
        assert!(matches!(ui.modal, Some(Modal::Ask("installFilter", ..))));
        assert!(ui.busy.is_none());
        let _ = ui.update(M::Dismiss);
        ui.st["filterInstalled"] = json!(true);
        let _ = ui.update(M::Toggle);
        assert_eq!(ui.busy, Some("connect"));
    }
    #[test]
    fn stale_latency_and_reversed_animation() {
        let mut ui = fixture();
        let e = ui.epoch;
        ui.set_status(json!({"running":true}));
        let _ = ui.update(M::Pong(e, "before".into(), Some(10)));
        assert!(ui.delays.is_empty());
        // update() samples wall time. Check the transition at a fixed instant,
        // independent of UI initialization time on a cold Windows runner.
        ui.clock = ui.conn_time + Duration::from_millis(260);
        assert!(ui.animating());
        assert!((ui.power() - 0.5).abs() < 0.01);
        ui.set_status(json!({"running":false}));
        assert!((ui.power() - 0.5).abs() < 0.01);
        ui.clock += Duration::from_millis(900);
        assert_eq!(ui.power(), 0.);
        assert!(!ui.animating());
    }
    #[test]
    fn tray_refreshes_state_before_toggle() {
        let mut ui = fixture();
        let _ = ui.update(M::TrayToggle);
        assert_eq!(ui.busy, Some("trayState"));
        let response = json!({"status":{"running":true},"profile":ui.profile});
        let _ = ui.reply("trayState", Ok(response));
        assert_eq!(ui.busy, Some("disconnect"));
    }
}
