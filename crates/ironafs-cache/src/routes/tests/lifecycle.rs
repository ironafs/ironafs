// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The active request across separate owner calls.

use super::*;

struct Owner<'a> {
    routes: Routes<'a, 'static, 2>,
}

impl<'a> Owner<'a> {
    fn arrive(&mut self, fresh: Reservation<'a>) {
        self.routes
            .begin_request(fresh, RequestMode::Serving)
            .unwrap();
    }

    fn answer(&mut self) -> (RouteSerial, RouteSerial) {
        let now = live(5 * SECOND);
        let end = deadline(20 * SECOND);
        let mut request = self.routes.request().unwrap();
        let serial = install(&mut request, &replies(ROOT, 1, SECOND), &now)
            .unwrap()
            .unwrap();
        let short = with_permit_end(now, true, deadline(8 * SECOND));
        borrow_root(&mut request, &short, end, serial);
        let entry = replies(OTHER, 2, 5 * SECOND).entry;
        let candidate = stage_first_send(&mut request, &entry).unwrap().unwrap();
        (serial, candidate)
    }

    fn directory_kinds(&mut self) -> Result<BootDeadline, VfsError> {
        self.routes
            .request()?
            .check(&live(6 * SECOND), deadline(20 * SECOND))
    }

    fn check(&mut self, serial: RouteSerial) -> Result<VolumeId, VfsError> {
        self.routes
            .request()?
            .pair(key(ROOT), serial, &live(6 * SECOND), deadline(20 * SECOND))
            .map(Pair::volume)
    }

    fn settle(&mut self, candidate: RouteSerial) {
        let input = replies(OTHER, 2, 5 * SECOND);
        let now = live(6 * SECOND);
        let end = deadline(20 * SECOND);
        let mut request = self.routes.request().unwrap();
        assert_eq!(
            request.first_send(input.entry.key, &input.entry.call),
            Ok(Some(candidate)),
            "the first hand-off still owns its serial"
        );
        assert_eq!(
            request.check_entry(&input.entry, input.check, &now, end),
            Ok(())
        );
        assert_eq!(
            request.admit(&input, &now, end),
            Ok(true),
            "staging survives to settlement"
        );
    }

    fn end(&mut self) -> Reservation<'a> {
        self.routes
            .finish_request()
            .expect("end returns the request's fresh receipt")
    }
}

#[test]
fn owner_calls_share_the_active_request() {
    let account = Account::new(4096);
    let mut owner = Owner {
        routes: routes(&account, 100 * SECOND),
    };
    owner.arrive(account.reserve(64).unwrap());
    let (serial, candidate) = owner.answer();
    assert_eq!(
        account.reserved(),
        64 + 480,
        "fresh, kept pair and staging between calls"
    );
    assert_eq!(
        owner.directory_kinds(),
        Ok(deadline(8 * SECOND)),
        "extended permit cannot grow the cap"
    );
    assert_eq!(
        account.reserved(),
        64 + 480,
        "stage stays charged across views"
    );
    assert_eq!(
        owner.check(serial),
        Ok(VolumeId(1)),
        "borrow survives for claim"
    );
    owner.settle(candidate);
    drop(owner.end());
    assert_eq!(account.reserved(), 480, "two kept pairs after end");
}

#[test]
fn finish_returns_fresh_after_clearing_staging_and_borrows() {
    let account = Account::new(4096);
    let mut owner = Owner {
        routes: routes(&account, 100 * SECOND),
    };
    owner.arrive(account.reserve(64).unwrap());
    let (serial, _) = owner.answer();
    let fresh = owner.end();
    assert_eq!(fresh.bytes(), 64);
    assert_eq!(
        account.reserved(),
        64 + 240,
        "only fresh and the kept pair remain"
    );
    assert!(owner.routes.finish_request().is_none());
    owner.arrive(fresh);
    assert_eq!(
        owner.check(serial),
        Err(VfsError::Stale),
        "the next request needs its own borrow"
    );
    assert_eq!(
        owner.directory_kinds(),
        Ok(deadline(20 * SECOND)),
        "the next request has no old cap"
    );
    drop(owner.end());
    assert_eq!(account.reserved(), 240);
}

#[test]
fn close_or_retire_fences_between_views() {
    let account = Account::new(4096);
    for (closing, expected) in [(true, VfsError::Interrupted), (false, VfsError::Stale)] {
        let mut owner = Owner {
            routes: routes(&account, 100 * SECOND),
        };
        owner.arrive(account.reserve(64).unwrap());
        let (serial, _) = owner.answer();
        if closing {
            owner.routes.close();
        } else {
            owner.routes.retire_link(30);
        }
        assert_eq!(
            account.reserved(),
            64,
            "closing={closing}, staging and kept pair freed"
        );
        assert_eq!(
            owner.check(serial),
            Err(expected),
            "closing={closing}, pair access"
        );
        assert_eq!(
            owner.directory_kinds(),
            Err(expected),
            "closing={closing}, request check"
        );
        let entry = replies(OTHER, 2, 5 * SECOND).entry;
        assert_eq!(
            owner
                .routes
                .request()
                .unwrap()
                .first_send(entry.key, &entry.call),
            Err(expected),
            "closing={closing}, hand-off fenced"
        );
        drop(owner.end());
        assert_eq!(account.reserved(), 0);
    }
}

#[test]
fn begin_while_active_refuses_and_defeats_the_old_request() {
    let account = Account::new(4096);
    let mut owner = Owner {
        routes: routes(&account, 100 * SECOND),
    };
    owner.arrive(account.reserve(64).unwrap());
    let (serial, _) = owner.answer();
    let refused = owner
        .routes
        .begin_request(account.reserve(32).unwrap(), RequestMode::Startup)
        .unwrap_err();
    assert_eq!(refused.bytes(), 32);
    drop(refused);
    assert_eq!(
        account.reserved(),
        64 + 240,
        "old fresh receipt and kept pair only"
    );
    assert_eq!(owner.directory_kinds(), Err(VfsError::Stale));
    assert_eq!(owner.check(serial), Err(VfsError::Stale));
    assert!(
        owner
            .routes
            .store
            .places
            .iter()
            .all(|place| place.borrow.is_none())
    );
    assert_eq!(owner.end().bytes(), 64);
}

#[test]
fn a_view_requires_an_active_request() {
    let account = Account::new(4096);
    let mut routes = routes(&account, 100 * SECOND);
    assert!(matches!(routes.request(), Err(VfsError::Stale)));
    assert!(routes.finish_request().is_none());
    assert_eq!(account.reserved(), 0);
}

#[test]
fn drop_releases_kept_and_active_charges() {
    let account = Account::new(4096);
    let mut owner = Owner {
        routes: routes(&account, 100 * SECOND),
    };
    owner.arrive(account.reserve(64).unwrap());
    let _ = owner.answer();
    assert_eq!(account.reserved(), 64 + 480);
    drop(owner);
    assert_eq!(account.reserved(), 0);
}
