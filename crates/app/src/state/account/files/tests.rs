use spotium_engine::account::Members;
use spotium_engine::api::models::{PlayableItem, Track};
use spotium_engine::local_files;

use super::super::tests::*;
use super::*;
use crate::state::devices::tests::away;

const FOLDER: &str = "/Users/me/Music/Mine";

fn local(title: &str) -> String {
    format!("spotify:local:Some+One:An+Album:{title}:100")
}

fn episode(name: &str) -> String {
    format!("spotify:episode:{name}")
}

/// Songs of the folder, the first the newest.
fn found(titles: &[&str]) -> Found {
    let songs = titles.iter().zip(1..).map(|(title, at)| local_files::Song {
        uri: local(title),
        path: PathBuf::from(format!("{FOLDER}/{title}.mp3")),
        title: title.to_string(),
        artists: "Some One".to_string(),
        album: Some("An Album".to_string()),
        duration_ms: 100_000,
        image: None,
        added_ms: 2_000_000_000_000 - at * 1_000_000,
    });
    Found {
        songs: songs.collect(),
        skipped: 0,
        whole: true,
    }
}

fn imported(name: &str, title: &str) -> Imported {
    Imported {
        uri: episode(name),
        local: Some(local(title)),
        title: title.to_string(),
        artists: "Some One".to_string(),
        duration_ms: 100_000,
        added_ms: 1_000_000_000_000,
        playable: true,
        ..Imported::default()
    }
}

fn finds(state: &mut State, titles: &[&str], now: Instant) {
    let found = Arc::new(found(titles));
    let folder = PathBuf::from(FOLDER);
    state.event(Event::LocalFiles { folder, found }, now);
}

/// A folder with two songs, and the player started since.
fn with_files(now: Instant) -> State {
    in_folder(opened(now), now)
}

fn in_folder(mut state: State, now: Instant) -> State {
    state.settings.local_files_folder = Some(FOLDER.to_string());
    state.look_for_files(now);
    finds(&mut state, &["one", "two"], now);
    commands(&mut state);
    state
}

/// The answer to the newest question that `which` picks.
fn answers(
    state: &mut State,
    which: impl Fn(&Ask) -> bool,
    result: Result<Answer, Problem>,
    now: Instant,
) {
    let ids = state.account.asked.iter();
    let ids = ids.filter(|(_, ask)| which(ask)).map(|(id, _)| *id);
    let id = ids.max().expect("it was asked");
    answer(state, id, result, now);
}

const HOUR: u64 = 3_600_000;

fn allowed(state: &mut State, left_ms: u64, now: Instant) {
    if !state.is_asked(&Ask::Allowance) {
        state.ask(Ask::Allowance);
    }
    let allowance = Allowance {
        total_ms: 100 * HOUR,
        left_ms,
    };
    let is = |ask: &Ask| *ask == Ask::Allowance;
    answers(state, is, Ok(Answer::Allowance(allowance)), now);
}

fn listed(state: &mut State, files: Vec<Imported>, now: Instant) {
    if !state.is_asked(&Ask::Files) {
        state.ask(Ask::Files);
    }
    let is = |ask: &Ask| *ask == Ask::Files;
    answers(state, is, Ok(Answer::Files(files)), now);
}

/// Two songs on the Mac, the second also in the account, which has a third.
fn with_account(now: Instant) -> State {
    let mut state = with_files(now);
    allowed(&mut state, 90 * HOUR, now);
    listed(
        &mut state,
        vec![imported("e2", "two"), imported("e3", "three")],
        now,
    );
    commands(&mut state);
    state
}

fn rows(state: &State) -> Vec<String> {
    let page = state.page.as_ref().unwrap();
    let view = page.view();
    let rows = view.iter().map(|&row| page.song(row).unwrap().uri.clone());
    rows.collect()
}

fn restarts(state: &mut State) -> usize {
    let out = state.out.drain(..);
    out.filter(|out| matches!(out, Out::Restart(_))).count()
}

fn said(state: &State) -> &str {
    state.notice.as_ref().map_or("", |notice| &notice.text)
}

fn pick(state: &mut State, titles: &[&str], now: Instant) {
    let path = |title: &str| format!("/tmp/{title}.mp3");
    let paths: Vec<String> = titles.iter().map(|title| path(title)).collect();
    state.local_pick(&paths);
    let drafts = titles.iter().map(|title| {
        Ok(Draft {
            path: path(title).into(),
            title: title.to_string(),
            artists: "Some One".to_string(),
            album: None,
            duration_ms: HOUR,
            image: None,
            uri: local(title),
        })
    });
    state.event(Event::FilesRead(drafts.collect()), now);
}

/// Sends everything that is picked.
fn import(state: &mut State, now: Instant) {
    let picked = state.files().picked.unwrap();
    let wanted: Vec<Wanted> = picked
        .files
        .iter()
        .map(|(id, file)| Wanted {
            id: id.to_string(),
            title: file.title.clone(),
            ..Wanted::default()
        })
        .collect();
    state.local_import(&wanted, now);
}

fn uploads(state: &mut State) -> Vec<Upload> {
    let asked = asked(state).into_iter();
    asked
        .filter_map(|(_, ask)| match ask {
            Ask::Import(upload) => Some(upload),
            _ => None,
        })
        .collect()
}

fn statuses(state: &State) -> Vec<(String, &'static str)> {
    let lines = state.files().importing.into_iter();
    lines
        .map(|line| (line.title.to_string(), line.status))
        .collect()
}

fn is_import(ask: &Ask) -> bool {
    matches!(ask, Ask::Import(_))
}

#[test]
fn the_folder_has_a_page_of_its_own() {
    let now = Instant::now();
    let mut state = with_files(now);
    assert!(state.files().here);
    assert_eq!(state.files().files, 2);
    state.open(LOCAL, now);
    assert_eq!(rows(&state), [local("one"), local("two")]);
    let page = state.page.as_ref().unwrap();
    assert!(page.whole());
    assert_eq!(state.file_places(&local("one")), (true, false));
}

#[test]
fn without_a_folder_there_is_nothing_to_look_at() {
    let now = Instant::now();
    let mut state = opened(now);
    state.look_for_files(now);
    assert!(commands(&mut state).is_empty());
    assert!(!state.files().here);
    state.open(LOCAL, now);
    let whole = |state: &State| state.page.as_ref().unwrap().whole();
    assert!(!whole(&state), "the account may have some");
    let is = |ask: &Ask| *ask == Ask::Allowance;
    answers(&mut state, is, Err(problem()), now);
    assert!(whole(&state));
    assert!(rows(&state).is_empty());
}

#[test]
fn a_file_starts_at_once_on_its_page() {
    let now = Instant::now();
    let mut state = with_files(now);
    state.open(LOCAL, now);
    commands(&mut state);
    state.play_from(Some(1), now);
    assert_eq!(state.player.song.as_ref().unwrap().name, "two");
    let load = loads(&mut state).remove(0);
    assert_eq!(load.context_uri, None, "Spotify has no such list");
    assert_eq!(load.uris, [local("one"), local("two")]);
    assert_eq!((load.offset_index, load.play), (Some(1), true));
}

#[test]
fn a_file_starts_at_once_in_a_playlist() {
    let now = Instant::now();
    let mut state = in_folder(connected(now), now);
    state.event(Event::Local(Box::new(engine(None, 0))), now);
    state.open(LIST_URI, now);
    let generation = state.page.as_ref().unwrap().generation;
    let mut list = songs(&["a", "b", "c"]);
    for (at, title) in [(1, "two"), (2, "gone")] {
        list.items[at].item = Some(PlayableItem::Track(Track {
            uri: local(title),
            name: title.to_string(),
            duration_ms: 100_000,
            is_local: true,
            ..Track::default()
        }));
    }
    state.event(
        Event::Api(Box::new(ApiResponse::PlaylistItems {
            id: "abc".to_string(),
            offset: 0,
            generation,
            result: Ok(list),
        })),
        now,
    );
    commands(&mut state);
    state.play_from(Some(1), now);
    let load = loads(&mut state).remove(0);
    assert_eq!(load.context_uri.as_deref(), Some(LIST_URI));
    assert_eq!(load.offset_uri, Some(local("two")));
    assert_eq!(load.instead, [local("two")], "the last one is not here");

    state.play_from(Some(2), now);
    assert!(loads(&mut state).is_empty());
    assert!(failed(&state));
}

#[test]
fn a_new_file_is_noticed_and_plays_once_the_player_knows_it() {
    let now = Instant::now();
    let mut state = with_files(now);
    state.open(LOCAL, now);
    commands(&mut state);
    finds(&mut state, &["new", "one", "two"], now);
    assert_eq!(state.page.as_ref().unwrap().total(), 3);

    state.play_from(Some(1), now);
    // The whole list goes to the player, the new one with it.
    assert_eq!(restarts(&mut state), 1);
    let (load, _) = state.pending_load.clone().unwrap();
    assert_eq!(load.uris[1], local("one"));
    assert!(state.account.files.fresh.is_empty());
}

#[test]
fn the_page_is_read_again_while_it_is_open() {
    let now = Instant::now();
    let mut state = with_files(now);
    let scans = |state: &mut State| {
        let commands = commands(state).into_iter();
        commands
            .filter(|command| matches!(command, Command::ScanLocalFiles(_)))
            .count()
    };
    state.open(LOCAL, now);
    assert_eq!(scans(&mut state), 1);
    state.local_refresh(now);
    assert_eq!(scans(&mut state), 0, "it is being read");
    finds(&mut state, &["one"], now);
    let later = now + LOOKS_AGAIN;
    assert!(state.deadline().is_some_and(|at| at <= later));
    state.tick(later);
    assert_eq!(scans(&mut state), 1);
    finds(&mut state, &["one"], later);
    state.open(LIST_URI, later);
    commands(&mut state);
    state.tick(later + LOOKS_AGAIN);
    assert_eq!(scans(&mut state), 0, "nobody looks at it");
}

#[test]
fn an_answer_about_another_folder_is_not_shown() {
    let now = Instant::now();
    let mut state = with_files(now);
    state.look_for_files(now);
    state.settings.local_files_folder = Some("/Users/me/Other".to_string());
    commands(&mut state);
    finds(&mut state, &["wrong"], now);
    assert!(!state.account.files.here.contains_key(&local("wrong")));
    let again = commands(&mut state);
    assert!(again.iter().any(|command| matches!(
        command,
        Command::ScanLocalFiles(folder) if folder.ends_with("Other")
    )));
}

#[test]
fn a_file_that_is_in_both_places_has_one_row() {
    let now = Instant::now();
    let mut state = with_account(now);
    state.open(LOCAL, now);
    assert_eq!(rows(&state), [local("one"), local("two"), episode("e3")]);
    assert_eq!(state.file_places(&local("two")), (true, true));
    assert_eq!(state.file_places(&episode("e3")), (false, true));
    assert_eq!(state.files().hours, Some((10, 100)));
    state.local_only("mac");
    assert_eq!(rows(&state), [local("one"), local("two")]);
    state.local_only("account");
    assert_eq!(rows(&state), [local("two"), episode("e3")]);
    state.local_only("all");
    assert_eq!(rows(&state).len(), 3);
}

#[test]
fn an_account_without_the_feature_keeps_its_folder() {
    let now = Instant::now();
    let mut state = with_files(now);
    let refused = |status| Problem {
        status,
        ..Problem::default()
    };
    let is = |ask: &Ask| *ask == Ask::Allowance;
    state.ask(Ask::Allowance);
    answers(&mut state, is, Err(refused(None)), now);
    assert_ne!(state.files().refused, Some(NOT_YET), "the line was down");
    state.ask(Ask::Allowance);
    answers(&mut state, is, Err(refused(Some(403))), now);
    assert_eq!(state.files().refused, Some(NOT_YET));
    assert_eq!(state.files().hours, None);
    state.open(LOCAL, now);
    assert_eq!(rows(&state).len(), 2);

    commands(&mut state);
    state.local_pick(&["/tmp/a.mp3".to_string()]);
    assert!(state.files().picked.is_none());
    assert_eq!(said(&state), NOT_YET);
}

#[test]
fn nothing_is_sent_before_the_button() {
    let now = Instant::now();
    let mut state = with_account(now);
    pick(&mut state, &["three", "four", "five"], now);
    state.local_pick(&["/tmp/words.txt".to_string()]);
    let picked = state.files().picked.unwrap();
    assert_eq!(picked.files.len(), 2);
    assert_eq!(
        picked.left_out.unwrap(),
        "1 file can't be imported. 1 file is in your account already"
    );
    assert!(uploads(&mut state).is_empty());
    state.local_pick_close();
    assert!(state.files().picked.is_none());
    assert!(uploads(&mut state).is_empty());
}

#[test]
fn one_file_goes_after_the_other() {
    let now = Instant::now();
    let mut state = with_account(now);
    state.open(LOCAL, now);
    pick(&mut state, &["four", "five"], now);
    commands(&mut state);
    import(&mut state, now);
    let line = |title: &str, status| (title.to_string(), status);
    assert_eq!(
        statuses(&state),
        [line("four", "sending"), line("five", "waiting")]
    );
    let sent = uploads(&mut state);
    assert_eq!(sent.len(), 1);
    sent[0].progress.set(1, 2);
    state.tick(now + DRAWS);
    assert_eq!(state.files().importing[0].share, 0.5);

    answers(
        &mut state,
        is_import,
        Ok(Answer::Import(episode("e4"))),
        now,
    );
    assert_eq!(uploads(&mut state).len(), 1);
    assert_eq!(
        statuses(&state),
        [line("four", "processing"), line("five", "sending")]
    );

    // It is on the list, and Spotify still works on it: one line is enough.
    let mut four = imported("e4", "four");
    four.playable = false;
    listed(&mut state, vec![four, imported("e3", "three")], now);
    assert_eq!(statuses(&state), [line("five", "sending")]);
    commands(&mut state);
    state.tick(now + Duration::from_secs(10));
    let ready = Ask::Readiness(episode("e4"));
    assert!(asked(&mut state).iter().any(|(_, ask)| *ask == ready));
    answers(
        &mut state,
        |ask| *ask == ready,
        Ok(Answer::Readiness(Readiness::Ready)),
        now,
    );
    listed(
        &mut state,
        vec![imported("e4", "four"), imported("e3", "three")],
        now,
    );
    assert!(rows(&state).contains(&episode("e4")));
    assert_eq!(state.account.files.importing.len(), 1);
}

#[test]
fn a_file_too_long_for_the_account_stays_here() {
    let now = Instant::now();
    let mut state = with_account(now);
    allowed(&mut state, HOUR, now);
    pick(&mut state, &["four", "five"], now);
    commands(&mut state);
    import(&mut state, now);
    assert!(uploads(&mut state).is_empty());
    assert!(failed(&state));
    assert!(state.files().picked.is_some(), "one can be taken out");
}

#[test]
fn a_full_account_fails_the_ones_that_wait_too() {
    let now = Instant::now();
    let mut state = with_account(now);
    pick(&mut state, &["four", "five"], now);
    commands(&mut state);
    import(&mut state, now);
    commands(&mut state);
    let full = Problem {
        status: Some(429),
        reason: Some("quota".to_string()),
        ..Problem::default()
    };
    answers(&mut state, is_import, Err(full), now);
    assert!(uploads(&mut state).is_empty(), "nothing is sent by itself");
    let lines = state.files().importing;
    assert!(
        lines
            .iter()
            .all(|line| line.status == "failed" && !line.again)
    );
    let id = lines[0].id.to_string();
    state.local_again(&id, now);
    assert!(uploads(&mut state).is_empty());
    state.local_forget(&id);
    assert_eq!(state.files().importing.len(), 1);
}

#[test]
fn a_failed_file_goes_again_only_when_asked() {
    let now = Instant::now();
    let mut state = with_account(now);
    pick(&mut state, &["four"], now);
    commands(&mut state);
    import(&mut state, now);
    commands(&mut state);
    answers(&mut state, is_import, Err(problem()), now);
    state.tick(now + Duration::from_secs(600));
    assert!(uploads(&mut state).is_empty());
    let id = state.files().importing[0].id.to_string();
    state.local_again(&id, now);
    assert_eq!(uploads(&mut state).len(), 1);
}

#[test]
fn a_stopped_file_that_got_through_is_taken_out_again() {
    let now = Instant::now();
    let mut state = with_account(now);
    pick(&mut state, &["four"], now);
    commands(&mut state);
    import(&mut state, now);
    let sent = uploads(&mut state).remove(0);
    let id = state.files().importing[0].id.to_string();
    state.local_stop(&id, now);
    assert!(sent.progress.is_stopped());
    assert!(state.files().importing.is_empty());
    answers(
        &mut state,
        is_import,
        Ok(Answer::Import(episode("e4"))),
        now,
    );
    let gone = Ask::RemoveFile(episode("e4"));
    assert!(asked(&mut state).iter().any(|(_, ask)| *ask == gone));
}

#[test]
fn a_removed_file_is_gone_at_once_and_back_when_spotify_refuses() {
    let now = Instant::now();
    let mut state = with_account(now);
    state.open(LOCAL, now);
    commands(&mut state);
    state.local_remove(&episode("e3"));
    state.local_remove(&local("one"));
    assert_eq!(rows(&state), [local("one"), local("two")]);
    let gone = Ask::RemoveFile(episode("e3"));
    let asks: Vec<Ask> = asked(&mut state).into_iter().map(|(_, ask)| ask).collect();
    assert_eq!(asks, std::slice::from_ref(&gone));
    answers(&mut state, |ask| *ask == gone, Err(problem()), now);
    assert_eq!(rows(&state).len(), 3);
    assert!(failed(&state));

    // The one that is also on the Mac stays there.
    state.local_remove(&local("two"));
    answers(
        &mut state,
        |ask| matches!(ask, Ask::RemoveFile(_)),
        Ok(Answer::Done),
        now,
    );
    // The list lags behind.
    listed(
        &mut state,
        vec![imported("e2", "two"), imported("e3", "three")],
        now,
    );
    assert_eq!(state.file_places(&local("two")), (true, false));
}

#[test]
fn a_link_is_made_once_and_copied() {
    let now = Instant::now();
    let mut state = with_account(now);
    state.local_share(&local("two"), now);
    state.local_share(&local("two"), now);
    assert_eq!(asked(&mut state).len(), 1);
    let link = "https://open.spotify.com/episode/e2?pt=made-up".to_string();
    let is = |ask: &Ask| matches!(ask, Ask::ShareFile(_));
    answers(&mut state, is, Ok(Answer::Link(link.clone())), now);
    let copies = |state: &mut State| {
        let out = state.out.drain(..).filter_map(|out| match out {
            Out::Copy(link) => Some(link),
            _ => None,
        });
        out.collect::<Vec<_>>()
    };
    assert_eq!(copies(&mut state), std::slice::from_ref(&link));
    state.local_share(&local("two"), now);
    assert_eq!(copies(&mut state), [link]);
    assert!(asked(&mut state).is_empty());
    // One that is only on the Mac cannot be shared.
    state.local_share(&local("one"), now);
    assert!(asked(&mut state).is_empty());
}

#[test]
fn access_is_taken_back_from_one_person() {
    let now = Instant::now();
    let mut state = with_account(now);
    state.local_people(Some(&episode("e3")));
    assert!(state.files().people.unwrap().loading);
    let members = Members {
        names: ["me", "ann", "ben"].map(str::to_string).to_vec(),
        most: Some(10),
    };
    let is = |ask: &Ask| matches!(ask, Ask::Members(_));
    answers(&mut state, is, Ok(Answer::Members(members)), now);
    let names = |state: &State| {
        let people = state.files().people.unwrap().items.into_iter();
        people.map(|person| person.id).collect::<Vec<_>>()
    };
    assert_eq!(names(&state), ["ann", "ben"]);
    asked(&mut state);
    state.local_take_back(&episode("e3"), "ann");
    state.local_take_back(&episode("e3"), "ann");
    assert_eq!(asked(&mut state).len(), 1);
    assert!(state.files().people.unwrap().items[0].pending);
    let is = |ask: &Ask| matches!(ask, Ask::TakeBack { .. });
    answers(&mut state, is, Err(problem()), now);
    assert_eq!(names(&state).len(), 2);
    assert!(failed(&state));
    state.local_take_back(&episode("e3"), "ann");
    answers(&mut state, is, Ok(Answer::Done), now);
    assert_eq!(names(&state), ["ben"]);
    state.local_people(None);
    assert!(state.files().people.is_none());
}

#[test]
fn another_device_gets_what_the_account_has() {
    let now = Instant::now();
    let mut state = in_folder(away(now), now);
    allowed(&mut state, HOUR, now);
    listed(&mut state, vec![imported("e2", "two")], now);
    state.open(LOCAL, now);
    commands(&mut state);
    state.play_from(Some(0), now);
    assert_eq!(said(&state), ONLY_HERE);
    assert!(commands(&mut state).is_empty());
    state.play_from(Some(1), now);
    let sent = commands(&mut state).into_iter().find_map(|command| {
        let Command::Api(ApiRequest::Remote {
            play: Some(play), ..
        }) = command
        else {
            return None;
        };
        Some(play)
    });
    let sent = format!("{sent:?}");
    assert!(sent.contains(&episode("e2")), "{sent}");
    assert!(!sent.contains("spotify:local:"), "{sent}");
}

#[test]
fn signing_out_keeps_the_folder_and_nothing_else() {
    let now = Instant::now();
    let mut state = with_account(now);
    pick(&mut state, &["four"], now);
    commands(&mut state);
    import(&mut state, now);
    let sent = uploads(&mut state).remove(0);
    state.forget_account();
    assert!(sent.progress.is_stopped());
    let files = state.files();
    assert_eq!((files.files, files.imported), (2, 0));
    assert!(files.hours.is_none() && files.importing.is_empty());
}
