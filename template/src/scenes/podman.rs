//! The 30 scenes from the Podman video (transcribed 1:1 from engine.html). Use them as examples.
use crate::helpers::Icon::{Check, Cross, Warn};
use crate::helpers::*;
use crate::paint::*;
use crate::scene::Els;
use crate::theme::c::*;

pub fn add(r: &mut Reg) {
    r.add(
        "01_coldopen_promise",
        12,
        txt(1250, 160, "&gt;_", o().size(520).weight(800).mono().color(rgba(61, 220, 132, 0.07)).at(0).fade().dur(1))
            + txt(160, 210, "Rootless Podman", o().size(124).weight(900).ls(-3).at(0.15))
            + txt(160, 350, "in 10 minutes", o().size(124).weight(900).ls(-3).color(G).at(0.55))
            + icon(Check, 160, 585, 64, o().at(1.6).pop())
            + txt(255, 588, "No root daemon", o().size(56).at(1.6).left())
            + icon(Check, 160, 690, 64, o().at(4.8).pop())
            + txt(255, 693, "Fix the 2 permission errors", o().size(56).at(4.8).left())
            + icon(Check, 160, 795, 64, o().at(7.6).pop())
            + txt(255, 798, "Containers that survive a reboot", o().size(56).at(7.6).left()),
    );

    r.add(
        "02_intro_brand",
        8,
        txt(
            0,
            330,
            r#"<span class="g">&gt;_</span> CodeOps HQ<span class="g" data-in="0.2" data-anim="blink">▌</span>"#,
            o().size(150).weight(800).mono().w(1920).center().at(0.15).pop().dur(0.7),
        ) + txt(0, 560, "Running Docker on Linux? This one’s for you.", o().size(56).weight(600).color(GR).w(1920).center().at(1.3))
            + chip(540, 690, 90, "Laptop", G, o().size(40).w(260).at(2.0).pop())
            + chip(830, 690, 90, "Homelab", G, o().size(40).w(260).at(2.3).pop())
            + chip(1120, 690, 90, "VPS", G, o().size(40).w(260).at(2.6).pop()),
    );

    {
        let rows = [
            ("Why Podman is different", ""),
            ("Drop-in install", ""),
            ("Fixing the friction", "volumes · UIDs · ports"),
            ("Compose &amp; Pods", ""),
            ("Quadlets", ""),
        ];
        let ins = [1.0, 4.5, 8.5, 12.0, 13.5];
        let mut h = label("THE PLAN") + title("The plan", o().y(105).size(96));
        for (i, (a, b)) in rows.iter().enumerate() {
            let y = 270 + i * 140;
            h += num(160, y, i + 1, o().at(ins[i]).pop().color(if i == 4 { O } else { G }));
            h += txt(290, y + 10, a, o().size(58).weight(800).at(ins[i]).left());
            if !b.is_empty() {
                h += txt(1000, y + 22, b, o().size(40).weight(600).color(GR).at(ins[i] + 0.3).fade());
            }
        }
        h += chip(640, 270 + 4 * 140 + 8, 70, "the reason I switched", O, o().at(15.5).pop().size(28));
        r.add("03_intro_roadmap", 20, h);
    }

    r.add_card("04_ch1_title", chapter_card(1, "Daemonless &amp; Rootless", "Why Podman isn’t just a Docker clone"));

    {
        let x = [330.0, 735.0, 1140.0, 1545.0];
        let (w, hh, yd, yp) = (315.0, 170.0, 255.0, 660.0);
        let mut h = label("01 · DAEMONLESS &amp; ROOTLESS") + title("Who runs your containers?", o().y(100).size(66));
        h += txt(80, yd + 62.0, "DOCKER", o().size(40).weight(800).mono().color(B).at(0.6).fade());
        h += node(x[0], yd, w, hh, "docker", "CLI · runs as you", B, o().at(1.0));
        h += node(x[1], yd, w, hh, "docker.sock", "the API socket", B, o().at(2.2).tsize(36));
        h += node(x[2], yd, w, hh, "dockerd", "daemon · always on", O, o().at(3.4).glow());
        h += chip(x[2] + 92.0, yd - 34.0, 64, "ROOT", O, o().fill().at(4.4).pop());
        h += node(x[3], yd, w, hh, "containers", "started by root", O, o().at(5.6));
        h += div(80, 540, 1780, 2, o().bg(LINE).at(11.5).fade());
        h += txt(80, yp + 62.0, "PODMAN", o().size(40).weight(800).mono().color(G).at(12.5).fade());
        h += node(x[0], yp, w, hh, "podman", "runs as you", G, o().at(13.5));
        h += node(x[1], yp, w, hh, "conmon", "tiny monitor · you", G, o().at(15.0));
        h += node(x[2], yp, w, hh, "container", "UID 1000 = you", G, o().at(16.5).glow());
        h += chip(x[2] + 105.0, yp - 34.0, 64, "YOU", G, o().fill().at(17.5).pop());
        h += node(x[3], yp, w, hh, "no daemon", "nothing runs in the background", G, o().at(18.8).dashed().tcolor(G).ssize(24));
        let (yc1, yc2) = (yd + hh / 2.0, yp + hh / 2.0);
        h += svg(
            arrow(x[0] + w + 8.0, yc1, x[1] - 8.0, yc1, o().at(1.8).color(B))
                + arrow(x[1] + w + 8.0, yc1, x[2] - 8.0, yc1, o().at(3.0).color(B))
                + arrow(x[2] + w + 8.0, yc1, x[3] - 8.0, yc1, o().at(4.8).color(O))
                + arrow(x[0] + w + 8.0, yc2, x[1] - 8.0, yc2, o().at(14.4).color(G))
                + arrow(x[1] + w + 8.0, yc2, x[2] - 8.0, yc2, o().at(15.9).color(G)),
        );
        r.add("05_ch1_who-runs-containers", 28, h);
    }

    {
        let mut h = label("01 · DAEMONLESS &amp; ROOTLESS") + title("To be fair…", o().y(100).size(88));
        h += txt(80, 215, "Docker has a rootless mode too. The difference is the design.", o().size(44).weight(600).color(GR).at(0.8));
        h += card(80, 340, 840, 560, B, o().at(1.6).pop());
        h += txt(140, 390, "Docker rootless mode", o().size(50).weight(800).mono().color(B).at(1.8));
        let left = [
            ("Opt-in, extra setup", 2.4),
            ("Added later", 2.8),
            (r#"dockerd still runs<br><span class="gr" style="font-size:36px">as your user</span>"#, 3.2),
        ];
        for (i, (s, t)) in left.iter().enumerate() {
            h += txt(140, 500 + i * 115, "•", o().size(48).color(B).at(*t));
            h += txt(190, 500 + i * 115, s, o().size(46).weight(600).at(*t).left());
        }
        h += card(1000, 340, 840, 560, G, o().at(4.0).pop());
        h += txt(1060, 390, "Podman", o().size(50).weight(800).mono().color(G).at(4.2));
        let right = [
            ("Rootless by design", 4.8),
            ("No daemon at all", 5.3),
            (r#"Same CLI, rootless<br><span class="gr" style="font-size:36px">or with sudo</span>"#, 5.8),
        ];
        for (i, (s, t)) in right.iter().enumerate() {
            h += icon(Check, 1060, 502 + i * 115, 48, o().at(*t).pop());
            h += txt(1130, 500 + i * 115, s, o().size(46).weight(600).at(*t).left());
        }
        r.add("06_ch1_docker-rootless-mode", 14, h);
    }

    r.add_card("07_ch2_title", chapter_card(2, "Install &amp; Drop-in", "Your muscle memory still works"));

    {
        let mut h = label("02 · INSTALL");
        h += codebox(160, 140, 1600, 130, r#"<span class="g">$</span>&nbsp;<span class="w">podman --version</span>"#, o().size(60).at(0.3).wipe().dur(1.0));
        h += txt(160, 330, "Which version do you need?", o().size(60).weight(800).at(1.2));
        let y = 640.0;
        h += bar(200, y, 1520, 14, hex(0x24324F), o().at(1.6).dur(0.9));
        h += bar(620, y, 1100, 14, G, o().at(3.6).dur(0.9));
        let marks = [
            (330.0, "4.3", "Debian 12", "no Quadlets", O, 2.4),
            (620.0, "4.4", "Quadlets", "arrive", W, 3.4),
            (1060.0, "5.x", "recommended", "pasta default", G, 4.6),
            (1480.0, "6.x", "latest", "slirp4netns gone", G, 5.6),
        ];
        for (x, v, a, b, col, t) in marks {
            h += div(x - 18.0, y - 11.0, 36, 36, o().bg(col).border(5, BG).radius(18).at(t).pop().dur(0.4));
            h += txt(x - 150.0, y - 110.0, v, o().size(64).weight(800).mono().color(col).w(300).center().at(t));
            h += txt(x - 170.0, y + 50.0, a, o().size(38).weight(700).w(340).center().at(t + 0.15));
            h += txt(x - 170.0, y + 100.0, b, o().size(32).weight(600).color(GR).w(340).center().at(t + 0.25));
        }
        h += txt(0, 900, r#"Need Quadlets? You need <span class="g">4.4 or newer</span>."#, o().size(50).weight(700).w(1920).center().at(7.0));
        r.add("08_ch2_version-check", 12, h);
    }

    {
        let mut h = label("02 · INSTALL") + title("Install: one package", o().y(100).size(88));
        let rows = [("Fedora", "sudo dnf install podman"), ("Ubuntu / Debian", "sudo apt install podman"), ("Arch", "sudo pacman -S podman")];
        for (i, (d, cmd)) in rows.iter().enumerate() {
            let (y, t) = (300.0 + i as f32 * 160.0, 1.0 + i as f32 * 0.8);
            h += txt(160, y + 32.0, d, o().size(46).weight(700).color(GR).at(t).left());
            h += codebox(620, y, 1140, 120, &format!(r#"<span class="g">$</span>&nbsp;<span class="w">{cmd}</span>"#), o().size(50).at(t + 0.2).wipe().dur(0.8));
        }
        h += txt(
            160,
            820,
            r#"Also pulls in <span class="g mono">crun</span> <span class="gr">(runtime)</span> and <span class="g mono">pasta</span> <span class="gr">(rootless networking)</span>"#,
            o().size(46).weight(700).at(3.8),
        );
        r.add("09_ch2_install", 12, h);
    }

    {
        let mut h = label("02 · INSTALL") + title("Rootless networking", o().y(100).size(88));
        h += card(160, 300, 760, 440, O, o().at(0.8).pop());
        h += icon(Cross, 220, 360, 72, o().at(1.0).pop());
        h += txt(220, 480, "slirp4netns", o().size(72).weight(800).mono().color(GR).at(1.0));
        h += strike(212, 525, 520, O, o().at(1.6));
        h += txt(220, 600, "Removed in Podman 6", o().size(44).weight(700).color(O).at(1.9));
        h += card(1000, 300, 760, 440, G, o().at(2.6).pop());
        h += icon(Check, 1060, 360, 72, o().at(2.8).pop());
        h += txt(1060, 480, "pasta", o().size(72).weight(800).mono().color(G).at(2.8));
        h += txt(1060, 600, "Default since Podman 5", o().size(44).weight(700).color(W).at(3.2));
        h += txt(0, 830, "Older guides still say “install slirp4netns” — skip it.", o().size(44).weight(600).color(GR).w(1920).center().at(4.4));
        r.add("10_ch2_pasta-networking", 10, h);
    }

    {
        let mut h = label("02 · INSTALL") + title("Keep your muscle memory", o().y(100).size(88));
        h += codebox(
            360,
            300,
            1200,
            160,
            r#"<span class="b">alias</span>&nbsp;<span class="w">docker</span><span class="gr">=</span><span class="g">podman</span>"#,
            o().size(76).at(0.8).wipe().dur(1.2).center().color(G),
        );
        for (i, cmd) in ["docker ps", "docker build", "docker run"].iter().enumerate() {
            let (x, t) = (270.0 + i as f32 * 470.0, 2.4 + i as f32 * 0.4);
            h += codebox(x, 560, 430, 110, &format!(r#"<span class="w">{cmd}</span>"#), o().size(44).at(t).pop().center());
            h += icon(Check, x + 395.0, 540, 52, o().at(t + 0.2).pop());
        }
        h += txt(
            0,
            790,
            r#"Tools that need a real <span class="mono w">docker</span> command or socket? Install <span class="mono g">podman-docker</span>"#,
            o().size(40).weight(600).color(GR).w(1920).center().at(4.4),
        );
        r.add("11_ch2_alias", 9, h);
    }

    {
        let mut h = label("02 · INSTALL") + title("Use full image names", o().y(100).size(88));
        h += icon(Cross, 160, 345, 72, o().at(1.0).pop());
        h += codebox(
            270,
            320,
            1490,
            130,
            r#"<span class="o">nginx</span>&nbsp;&nbsp;<span class="gr" style="font-family:Inter;font-weight:600;font-size:40px">→ may ask which registry you mean</span>"#,
            o().size(60).at(1.0).left(),
        );
        h += icon(Check, 160, 545, 72, o().at(2.2).pop());
        h += codebox(270, 520, 1490, 130, r#"<span class="g">docker.io/library/nginx</span>"#, o().size(60).at(2.2).left().color(G));
        h += txt(0, 760, "Podman doesn’t assume Docker Hub.", o().size(50).weight(700).w(1920).center().at(3.6));
        r.add("12_ch2_full-image-names", 10, h);
    }

    r.add_card("13_ch3_title", chapter_card(3, "Fixing the Friction", "UIDs · volumes · ports"));

    {
        let mut h = label("03 · FIXING THE FRICTION") + title("Root inside. You outside.", o().y(100).size(80));
        h += txt(200, 245, "INSIDE THE CONTAINER", o().size(30).weight(800).mono().color(GR).ls(2).at(0.6).fade());
        h += txt(1080, 245, "ON THE HOST", o().size(30).weight(800).mono().color(GR).ls(2).at(0.6).fade());
        h += node(200, 300, 620, 140, "UID 0", "root", O, o().at(1.2).tsize(52));
        h += node(1080, 300, 640, 140, "UID 1000", "you", G, o().at(2.6).tsize(52).glow());
        h += node(200, 480, 620, 140, "UID 1 – 65536", "other container users", B, o().at(4.0).tsize(46));
        h += node(1080, 480, 640, 140, "UID 100000 – 165535", "your sub-IDs", B, o().at(5.4).tsize(42));
        h += svg(arrow(840, 370, 1060, 370, o().at(2.0).color(G)) + arrow(840, 550, 1060, 550, o().at(4.8).color(B)));
        h += codebox(200, 680, 1520, 120, r#"<span class="gr">/etc/subuid</span>&nbsp;&nbsp;&nbsp;<span class="g">you:100000:65536</span>"#, o().size(50).at(10.5).wipe().dur(1.0));
        h += card(200, 840, 1520, 150, O, o().at(16.0).pop().bg(rgba(40, 20, 8, 0.85)));
        h += txt(
            240,
            862,
            r#"<span class="o" style="font-family:Inter;font-weight:800">Missing?</span>&nbsp; <span class="w">sudo usermod --add-subuids 100000-165535 --add-subgids 100000-165535 $USER</span>"#,
            o().size(29).mono().weight(700).nowrap().at(16.2).fade(),
        );
        // engine.html used padding-left:150px here; same as moving the text right
        h += txt(240 + 150, 920, r#"<span class="w">podman system migrate</span>"#, o().size(29).mono().weight(700).at(16.5).fade());
        r.add("14_ch3_uid-mapping", 22, h);
    }

    {
        let mut h = label("03 · FIXING THE FRICTION") + title("Permission denied on a volume?", o().y(95).size(72));
        h += node(660, 215, 600, 110, "permission denied", "", O, o().at(0.2).tsize(44).tcolor(O));
        h += node(180, 430, 600, 150, "SELinux", "Fedora · RHEL", B, o().at(1.2));
        h += node(180, 650, 600, 140, r#"-v ./data:/data<span class="g">:Z</span>"#, "labels the folder for this container", G, o().at(5.5).tsize(44).ssize(26));
        h += card(180, 830, 600, 160, O, o().at(12.0).pop().bg(rgba(40, 20, 8, 0.9)));
        h += icon(Warn, 215, 865, 64, o().at(12.2).pop());
        h += txt(305, 856, r#"Never <span class="mono o">:Z</span> on"#, o().size(40).weight(800).at(12.2).fade());
        h += txt(305, 912, "$HOME · /etc · /usr", o().size(38).weight(800).mono().color(O).at(12.4).fade());
        h += node(1140, 430, 600, 150, "UID mismatch", "Ubuntu · Arch", B, o().at(22.0));
        h += node(1000, 650, 420, 170, r#"<span class="g">:U</span>"#, "data folders<br>(e.g. a database)", G, o().at(37.0).tsize(64).ssize(26));
        h += node(1460, 650, 420, 170, "--userns=<br>keep-id", "dev folders you edit", G, o().at(45.0).tsize(36).tcolor(G).ssize(26));
        h += svg(
            arrow_pts(&[[960, 330], [960, 378], [480, 378], [480, 422]], o().at(0.7).color(B))
                + arrow(480, 585, 480, 642, o().at(5.0).color(G))
                + arrow_pts(&[[960, 330], [960, 378], [1440, 378], [1440, 422]], o().at(21.5).color(B))
                + arrow_pts(&[[1440, 585], [1440, 615], [1210, 615], [1210, 642]], o().at(36.5).color(G))
                + arrow_pts(&[[1440, 585], [1440, 615], [1670, 615], [1670, 642]], o().at(44.5).color(G)),
        );
        r.add("15_ch3_volume-permissions", 58, h);
    }

    {
        let mut h = label("03 · FIXING THE FRICTION") + title("Ports below 1024 need root", o().y(100).size(80));
        let y = 400.0;
        h += bar(200, y, 360, 26, O, o().at(0.8).dur(0.6));
        h += bar(566, y, 1154, 26, G, o().at(1.4).dur(0.9));
        h += txt(170, y - 80.0, "privileged · root only", o().size(38).weight(800).color(O).at(1.0));
        h += txt(900, y - 80.0, "fine for your user", o().size(38).weight(800).color(G).at(1.8));
        h += txt(185, y + 45.0, "0", o().size(36).mono().color(GR).at(1.0).fade());
        h += txt(470, y + 45.0, "1023 | 1024", o().size(36).mono().color(GR).at(1.4).fade());
        h += txt(1600, y + 45.0, "65535", o().size(36).mono().color(GR).at(2.0).fade());
        h += icon(Cross, 200, 590, 72, o().at(3.0).pop());
        h += codebox(300, 570, 520, 112, r#"<span class="o">-p 80:80</span>"#, o().size(60).at(3.0).left());
        h += icon(Check, 200, 740, 72, o().at(4.2).pop());
        h += codebox(300, 720, 560, 112, r#"<span class="g">-p 8080:80</span>"#, o().size(60).at(4.2).left().color(G));
        h += txt(900, 748, "+ a reverse proxy in front", o().size(48).weight(700).at(4.8).left());
        h += txt(
            200,
            905,
            r#"<span class="mono gr" style="font-size:32px">net.ipv4.ip_unprivileged_port_start=80</span>&nbsp; <span class="gr">← possible, but I keep the defaults</span>"#,
            o().size(36).weight(600).at(6.0).fade(),
        );
        r.add("16_ch3_ports", 14, h);
    }

    r.add_card("17_ch4_title", chapter_card(4, "Compose &amp; Pods", "Bring your YAML — and a new superpower"));

    {
        let mut h = label("04 · COMPOSE &amp; PODS") + title("podman compose is a thin wrapper", o().y(100).size(70));
        h += node(610, 230, 700, 130, "podman compose up -d", "", B, o().at(0.6).tsize(44));
        h += node(160, 500, 760, 170, "docker-compose", "used first, if installed", W, o().at(7.5));
        h += node(1000, 500, 760, 170, "podman-compose", "community tool · the fallback", W, o().at(9.5));
        h += svg(
            arrow_pts(&[[960, 365], [960, 430], [540, 430], [540, 492]], o().at(7.0).color(B))
                + arrow_pts(&[[960, 365], [960, 430], [1380, 430], [1380, 492]], o().at(9.0).color(B)),
        );
        h += card(160, 720, 760, 150, O, o().at(12.5).pop().bg(rgba(40, 20, 8, 0.85)));
        h += txt(195, 738, "needs the Podman socket:", o().size(32).weight(700).color(O).at(12.7).fade());
        h += txt(195, 795, "systemctl --user enable --now podman.socket", o().size(27).weight(700).mono().nowrap().at(12.9).fade());
        h += txt(1000, 760, r#"Most compose files run unchanged.<br><span class="g">Test yours first.</span>"#, o().size(46).weight(700).at(17.0).lh(1.3));
        r.add("18_ch4_compose-wrapper", 24, h);
    }

    {
        let mut h = label("04 · COMPOSE &amp; PODS") + title("Pods: a Kubernetes idea, built in", o().y(100).size(70));
        h += div(240, 230, 1440, 470, o().border(4, G).dashed().radius(40).bg(rgba(61, 220, 132, 0.04)).at(0.6).pop().dur(0.6));
        h += chip(290, 205, 56, "POD · one network · one IP", G, o().fill().at(1.0).pop().size(28));
        h += node(320, 360, 300, 200, "infra", "holds the network", GR, o().at(1.6).ssize(24));
        h += node(720, 360, 360, 200, "app", "your backend", B, o().at(2.2));
        h += node(1280, 360, 320, 200, "db", "your database", B, o().at(2.8));
        h += txt(1080, 400, "localhost", o().size(30).weight(700).mono().color(G).w(200).center().at(8.7).fade());
        h += svg(arrow(1090, 470, 1270, 470, o().at(8.5).color(G)));
        h += codebox(240, 790, 1060, 120, r#"<span class="g">$</span>&nbsp;<span class="w">podman kube generate mypod &gt; mypod.yaml</span>"#, o().size(38).at(11.5).wipe().dur(1.0));
        h += svg(arrow(1320, 850, 1420, 850, o().at(12.6).color(B)));
        h += chip(1440, 805, 90, "Kubernetes YAML", B, o().at(13.0).pop().size(34));
        r.add("19_ch4_pods", 20, h);
    }

    r.add_card("20_ch5_title", chapter_card(5, "Quadlets", "Containers that survive a reboot"));

    r.add(
        "21_ch5_who-restarts",
        12,
        label("05 · QUADLETS")
            + txt(0, 230, "No daemon…", o().size(84).weight(800).color(GR).w(1920).center().at(0.2))
            + txt(0, 345, "so who restarts your containers?", o().size(84).weight(900).w(1920).center().at(0.8))
            + txt(0, 520, "systemd", o().size(190).weight(800).mono().color(G).w(1920).center().at(2.4).pop().dur(0.7).text_glow(50, rgba(61, 220, 132, 0.45)))
            + txt(0, 790, "It already manages everything else on your machine.", o().size(46).weight(600).color(GR).w(1920).center().at(3.4)),
    );

    {
        let mut h = label("05 · QUADLETS") + title("The old way vs the new way", o().y(100).size(80));
        h += card(160, 290, 760, 460, O, o().at(0.8).pop());
        h += icon(Cross, 220, 350, 72, o().at(1.0).pop());
        h += txt(220, 475, "podman generate systemd", o().size(44).weight(800).mono().color(GR).at(1.0).nowrap());
        h += strike(212, 505, 620, O, o().at(1.6));
        h += txt(220, 590, "Deprecated", o().size(48).weight(800).color(O).at(1.9));
        h += txt(220, 650, "still works · no new features", o().size(36).weight(600).color(GR).at(2.1));
        h += card(1000, 290, 760, 460, G, o().at(2.8).pop());
        h += icon(Check, 1060, 350, 72, o().at(3.0).pop());
        h += txt(1060, 460, "Quadlets", o().size(80).weight(800).mono().color(G).at(3.0));
        h += txt(1060, 590, "The modern way", o().size(48).weight(800).at(3.3));
        h += txt(1060, 650, "a declarative file · systemd does the rest", o().size(32).weight(600).color(GR).at(3.5));
        r.add("22_ch5_old-vs-new", 10, h);
    }

    {
        let lines = [
            (r#"<span class="o">[Unit]</span>"#, 1.0),
            (r#"<span class="b">Description</span>=<span class="w">Nginx demo (rootless)</span>"#, 1.5),
            ("", 0.0),
            (r#"<span class="o">[Container]</span>"#, 2.4),
            (r#"<span class="b">Image</span>=<span class="w">docker.io/library/nginx:alpine</span>"#, 2.9),
            (r#"<span class="b">PublishPort</span>=<span class="w">8080:80</span>"#, 3.4),
            ("", 0.0),
            (r#"<span class="o">[Service]</span>"#, 4.3),
            (r#"<span class="b">Restart</span>=<span class="w">always</span>"#, 4.8),
            ("", 0.0),
            (r#"<span class="o">[Install]</span>"#, 5.7),
            (r#"<span class="b">WantedBy</span>=<span class="w">default.target</span>"#, 6.2),
        ];
        let mut h = label("05 · QUADLETS");
        h += window_card(300, 110, 1220, 880, "~/.config/containers/systemd/web.container", o().at(0.2).pop().dur(0.5));
        for (i, (s, t)) in lines.iter().enumerate() {
            if s.is_empty() {
                continue;
            }
            h += txt(360, 210 + i * 62, s, o().size(42).weight(700).mono().color(GR).nowrap().at(*t).wipe().dur(0.45));
        }
        h += div(
            335,
            210 + 10 * 62 - 14,
            760,
            2 * 62 + 16,
            o().border(4, G).radius(14).shadow(0, 0, 40, 0, rgba(61, 220, 132, 0.45)).at(7.0).pop().dur(0.5),
        );
        h += txt(1555, 210 + 10 * 62 + 4, "← starts it<br>at boot", o().size(44).weight(800).color(G).at(7.4).left().lh(1.2));
        r.add("23_ch5_quadlet-file", 20, h);
    }

    {
        let mut h = label("05 · QUADLETS") + title("From file to running service", o().y(100).size(76));
        let x = [100.0, 750.0, 1400.0];
        let (w, y, hh) = (420.0, 360.0, 190.0);
        h += node(x[0], y, w, hh, "web.container", "the file you write", W, o().at(0.8).tsize(42));
        h += node(x[1], y, w, hh, "web.service", "generated by Quadlet", B, o().at(2.4).tsize(42));
        h += node(x[2], y, w, hh, "container", "running · rootless", G, o().at(4.0).tsize(42).glow());
        h += txt(x[0] + w, y + 30.0, "daemon-reload", o().size(26).weight(700).mono().color(B).w(230).center().at(1.8).fade());
        h += txt(x[1] + w, y + 30.0, "start web", o().size(28).weight(700).mono().color(G).w(230).center().at(3.4).fade());
        h += svg(
            arrow(x[0] + w + 15.0, y + hh / 2.0, x[1] - 15.0, y + hh / 2.0, o().at(1.6).color(B))
                + arrow(x[1] + w + 15.0, y + hh / 2.0, x[2] - 15.0, y + hh / 2.0, o().at(3.2).color(G)),
        );
        h += codebox(300, 680, 1320, 100, r#"<span class="g">$</span>&nbsp;<span class="w">systemctl --user daemon-reload</span>"#, o().size(40).at(5.0).wipe().dur(0.8));
        h += codebox(300, 800, 1320, 100, r#"<span class="g">$</span>&nbsp;<span class="w">systemctl --user start web</span>"#, o().size(40).at(5.8).wipe().dur(0.8));
        r.add("24_ch5_file-to-service", 14, h);
    }

    {
        let mut h = label("05 · QUADLETS") + title("One gotcha", o().y(100).size(88));
        h += icon(Cross, 160, 330, 72, o().at(1.0).pop());
        h += codebox(270, 305, 1080, 120, r#"<span class="o">systemctl --user enable web</span>"#, o().size(50).at(1.0).left());
        h += txt(270, 450, "Fails: the unit is generated, not installed.", o().size(42).weight(700).color(O).at(1.6));
        h += icon(Check, 160, 600, 72, o().at(2.6).pop());
        h += codebox(
            270,
            575,
            1080,
            120,
            r#"<span class="o">[Install]</span>&nbsp;<span class="b">WantedBy</span>=<span class="w">default.target</span>"#,
            o().size(50).at(2.6).left().color(G),
        );
        h += txt(270, 720, "Already in your file. That’s what starts it at boot.", o().size(42).weight(700).color(G).at(3.2));
        r.add("25_ch5_enable-gotcha", 10, h);
    }

    r.add(
        "26_ch5_linger",
        10,
        label("05 · QUADLETS")
            + title("Last step", o().y(100).size(88))
            + codebox(260, 300, 1400, 160, r#"<span class="g">$</span>&nbsp;<span class="w">loginctl enable-linger $USER</span>"#, o().size(66).at(0.8).wipe().dur(1.2).color(G))
            + icon(Check, 260, 600, 72, o().at(2.4).pop())
            + txt(365, 600, "Your user services start at boot", o().size(58).weight(800).at(2.4).left())
            + txt(365, 690, "— no login needed", o().size(50).weight(700).color(GR).at(2.9).left()),
    );

    r.add(
        "27_ch5_reboot",
        6,
        spinner(900, 260, 120, o().at(0).spin().out(3.3))
            + txt(0, 440, r#"rebooting<span data-in="0" data-anim="dots"></span>"#, o().size(110).weight(800).mono().color(GR).w(1920).center().at(0.1).fade().out(3.3))
            + icon(Check, 900, 270, 120, o().at(3.7).pop())
            + txt(0, 440, "back up", o().size(130).weight(800).mono().color(G).w(1920).center().at(3.7).pop()),
    );

    {
        let mut h = label("RECAP") + title("Quick recap", o().y(100).size(96));
        let rows = [
            ("Docker’s daemon runs as root", "Rootless Podman takes that risk off the table", 1.5),
            ("Permission denied?", r#"SELinux → <span class="mono g">:Z</span> &nbsp;·&nbsp; UID mismatch → <span class="mono g">:U</span> or <span class="mono g">keep-id</span>"#, 7.0),
            ("Quadlets + linger", "Containers that survive a reboot, run by systemd", 13.0),
        ];
        for (i, (a, b, t)) in rows.iter().enumerate() {
            let y = 290 + i * 210;
            h += num(160, y, i + 1, o().at(*t).pop().s(96));
            h += txt(300, y - 2, a, o().size(60).weight(800).at(*t).left());
            h += txt(300, y + 78, b, o().size(42).weight(600).color(GR).at(t + 0.3).left());
        }
        r.add("28_recap", 22, h);
    }

    r.add(
        "29_next-video",
        12,
        label("NEXT VIDEO")
            + txt(0, 250, "Up next", o().size(52).weight(700).color(GR).w(1920).center().at(0.2))
            + txt(0, 330, "Full stack → Quadlets", o().size(120).weight(900).ls(-2).w(1920).center().at(0.6))
            + txt(0, 520, "App + database + reverse proxy on ports 80 &amp; 443", o().size(52).weight(600).color(GR).w(1920).center().at(1.4))
            + chip(760, 640, 100, "without root", O, o().fill().w(400).at(2.2).pop().size(44)),
    );

    r.add(
        "30_end-screen",
        20,
        txt(80, 60, r#"<span class="g">&gt;_</span> CodeOps HQ"#, o().size(52).weight(800).mono().at(0.2).fade())
            + txt(140, 210, "Watch next", o().size(64).weight(900).at(0.5))
            + bar(145, 300, 300, 8, G, o().at(0.8).dur(0.6))
            + txt(1250, 210, "Subscribe", o().size(64).weight(900).at(0.9))
            + bar(1255, 300, 280, 8, G, o().at(1.2).dur(0.6))
            + txt(1250, 330, "Linux · DevOps · Containers", o().size(38).weight(600).color(GR).at(1.4))
            + txt(0, 980, "Thanks for watching", o().size(36).weight(600).color(GR).w(1920).center().at(1.6).fade()),
    );
}

/// Loading spinner (grey ring + green quarter arc), `s` px square.
fn spinner(x: i32, y: i32, s: i32, opts: O) -> Els {
    use crate::scene::{El, Prim};
    let (x, y, s) = (x as f32, y as f32, s as f32);
    let k = s / 120.0;
    let mut prims = vec![];
    if let Some(path) = circle(x + 60.0 * k, y + 60.0 * k, 48.0 * k) {
        prims.push(Prim::Stroke { path, color: hex(0x24324F), width: 12.0 * k });
    }
    // quarter arc from 12 o'clock to 3 o'clock
    let (cx, cy, rr) = (x + 60.0 * k, y + 60.0 * k, 48.0 * k);
    let kk = 0.552_284_8 * rr;
    let mut pb = tiny_skia::PathBuilder::new();
    pb.move_to(cx, cy - rr);
    pb.cubic_to(cx + kk, cy - rr, cx + rr, cy - kk, cx + rr, cy);
    if let Some(path) = pb.finish() {
        prims.push(Prim::Stroke { path, color: G, width: 12.0 * k });
    }
    El::new(prims, R::new(x, y, s, s))
        .anim(opts.tin.map(|t| crate::scene::Anim { tin: t, kind: opts.anim.unwrap(), dur: opts.dur.unwrap_or(0.6), out: opts.out }))
        .into()
}
