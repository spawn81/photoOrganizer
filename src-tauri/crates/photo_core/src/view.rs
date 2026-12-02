//! Vista a finestre sul piano: ordinamento, filtro, ricerca ed esclusioni.
//!
//! La tabella del frontend è virtualizzata e chiede solo le righe visibili.
//! L'ordine per l'ultima richiesta resta in cache (un vettore di indici), così
//! lo scorrimento non riordina 100.000 righe a ogni pagina.

use crate::model::{
    DateSource, DestFolder, ExcludeTarget, PlanCounts, PlanPage, PlanQuery, PlanStatus, SortDir,
    SortKey,
};
use crate::plan::{PlanData, PlanRow};
use std::cmp::Ordering;

impl PlanData {
    /// Restituisce la finestra `offset..offset+limit` delle righe che soddisfano `q`.
    pub fn query(&mut self, q: &PlanQuery, offset: usize, limit: usize) -> PlanPage {
        self.ensure_view(q);
        let order = &self.view.as_ref().expect("vista appena calcolata").1;
        let items = order
            .iter()
            .skip(offset)
            .take(limit)
            .map(|&i| self.rows[i as usize].to_item())
            .collect();
        PlanPage {
            items,
            total: order.len() as u32,
        }
    }

    /// Cartelle che l'operazione creerà o riempirà, con il numero di file per ciascuna.
    /// Conta solo le righe che verranno davvero eseguite (non escluse, non saltate).
    pub fn dest_folders(&self) -> Vec<DestFolder> {
        let mut counts: std::collections::BTreeMap<&str, u32> = std::collections::BTreeMap::new();
        for r in &self.rows {
            let runs = matches!(r.status, PlanStatus::Ok | PlanStatus::Conflict)
                && !r.excluded
                && r.action != crate::model::PlanAction::Skip;
            if let (true, Some(dir)) = (runs, r.dest_dir_rel.as_deref()) {
                *counts.entry(dir).or_default() += 1;
            }
        }
        counts
            .into_iter()
            .map(|(path, count)| DestFolder {
                path: path.to_string(),
                count,
            })
            .collect()
    }

    /// Imposta o toglie l'esclusione e restituisce i conteggi aggiornati.
    pub fn set_excluded(&mut self, target: &ExcludeTarget, excluded: bool) -> PlanCounts {
        match target {
            ExcludeTarget::Ids(ids) => {
                for id in ids {
                    // Le righe sono ordinate per `id` (assegnato in ordine dalla scansione).
                    if let Ok(i) = self.rows.binary_search_by_key(id, |r| r.entry.id) {
                        self.rows[i].excluded = excluded;
                    }
                }
            }
            ExcludeTarget::Matching(q) => {
                self.ensure_view(q);
                let order = self
                    .view
                    .as_ref()
                    .expect("vista appena calcolata")
                    .1
                    .clone();
                for i in order {
                    self.rows[i as usize].excluded = excluded;
                }
            }
        }
        self.counts()
    }

    /// Calcola (o riusa) l'ordine delle righe per la richiesta `q`.
    fn ensure_view(&mut self, q: &PlanQuery) {
        let cached = self.view.as_ref().is_some_and(|(key, _)| key == q);
        if !cached {
            let mut idx: Vec<u32> = (0..self.rows.len() as u32)
                .filter(|&i| matches(&self.rows[i as usize], q))
                .collect();
            let rows = &self.rows;
            idx.sort_by(|&a, &b| {
                let (ra, rb) = (&rows[a as usize], &rows[b as usize]);
                let ord = compare(ra, rb, q.sort);
                let ord = if q.dir == SortDir::Desc {
                    ord.reverse()
                } else {
                    ord
                };
                // A parità, l'ordine di scansione rende il risultato stabile.
                ord.then(ra.entry.id.cmp(&rb.entry.id))
            });
            self.view = Some((q.clone(), idx));
        }
    }
}

fn matches(row: &PlanRow, q: &PlanQuery) -> bool {
    if q.status.is_some_and(|s| s != row.status) {
        return false;
    }
    match q.text.as_deref().map(str::trim).filter(|t| !t.is_empty()) {
        None => true,
        Some(t) => {
            let t = t.to_lowercase();
            row.to_item().name.to_lowercase().contains(&t)
                || row
                    .dest_rel()
                    .is_some_and(|d| d.to_lowercase().contains(&t))
        }
    }
}

/// Confronto per colonna. I valori mancanti vanno sempre in fondo con l'ordine crescente.
fn compare(a: &PlanRow, b: &PlanRow, key: SortKey) -> Ordering {
    match key {
        SortKey::Name => name_key(a).cmp(&name_key(b)),
        SortKey::Date => none_last(
            a.date.map(|d| (d.date.year, d.date.month, d.date.day)),
            b.date.map(|d| (d.date.year, d.date.month, d.date.day)),
        ),
        SortKey::DateSource => none_last(
            a.date.map(|d| source_rank(d.source)),
            b.date.map(|d| source_rank(d.source)),
        ),
        SortKey::Dest => none_last(
            a.dest_rel().map(|s| s.to_lowercase()),
            b.dest_rel().map(|s| s.to_lowercase()),
        ),
        SortKey::Status => status_rank(a.status).cmp(&status_rank(b.status)),
    }
}

fn name_key(r: &PlanRow) -> String {
    r.to_item().name.to_lowercase()
}

fn none_last<T: Ord>(a: Option<T>, b: Option<T>) -> Ordering {
    match (a, b) {
        (Some(x), Some(y)) => x.cmp(&y),
        (Some(_), None) => Ordering::Less,
        (None, Some(_)) => Ordering::Greater,
        (None, None) => Ordering::Equal,
    }
}

fn source_rank(s: DateSource) -> u8 {
    match s {
        DateSource::Exif => 0,
        DateSource::VideoMeta => 1,
        DateSource::FileName => 2,
        DateSource::Modified => 3,
    }
}

fn status_rank(s: PlanStatus) -> u8 {
    match s {
        PlanStatus::Ok => 0,
        PlanStatus::Conflict => 1,
        PlanStatus::Duplicate => 2,
        PlanStatus::NoDate => 3,
        PlanStatus::Ignored => 4,
        PlanStatus::AlreadyInPlace => 5,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{
        CivilDate, DetectedDate, FileEntry, MediaKind, PathRepr, PlanAction, PlanOptions,
    };
    use std::path::{Path, PathBuf};

    fn row(
        id: u32,
        name: &str,
        date: Option<(i32, u8, u8, DateSource)>,
        status: PlanStatus,
    ) -> PlanRow {
        let date = date.map(|(year, month, day, source)| DetectedDate {
            date: CivilDate { year, month, day },
            source,
        });
        PlanRow {
            entry: FileEntry {
                id,
                path: PathRepr::from_path(Path::new(&format!("/s/{name}"))),
                kind: MediaKind::Image,
                size: 1,
                modified: 0,
            },
            date,
            dest_dir_rel: date.map(|d| format!("{:04}/{:02}", d.date.year, d.date.month)),
            dest_name: name.to_string(),
            status,
            action: PlanAction::Move,
            excluded: false,
        }
    }

    fn plan(rows: Vec<PlanRow>) -> PlanData {
        PlanData {
            source: PathBuf::from("/s"),
            dest: PathBuf::from("/s"),
            options: PlanOptions::default(),
            rows,
            view: None,
        }
    }

    fn small() -> PlanData {
        plan(vec![
            row(
                0,
                "b.jpg",
                Some((2024, 3, 15, DateSource::Exif)),
                PlanStatus::Ok,
            ),
            row(
                1,
                "A.jpg",
                Some((2023, 1, 2, DateSource::FileName)),
                PlanStatus::Conflict,
            ),
            row(2, "c.jpg", None, PlanStatus::NoDate),
            row(
                3,
                "d.jpg",
                Some((2024, 3, 15, DateSource::Modified)),
                PlanStatus::Duplicate,
            ),
        ])
    }

    fn names(p: &PlanPage) -> Vec<&str> {
        p.items.iter().map(|i| i.name.as_str()).collect()
    }

    #[test]
    fn ordine_per_nome_senza_distinzione_di_maiuscole() {
        let mut p = small();
        let page = p.query(&PlanQuery::default(), 0, 10);
        assert_eq!(names(&page), ["A.jpg", "b.jpg", "c.jpg", "d.jpg"]);
        assert_eq!(page.total, 4);
    }

    #[test]
    fn ordine_decrescente() {
        let mut p = small();
        let q = PlanQuery {
            dir: SortDir::Desc,
            ..PlanQuery::default()
        };
        assert_eq!(
            names(&p.query(&q, 0, 10)),
            ["d.jpg", "c.jpg", "b.jpg", "A.jpg"]
        );
    }

    #[test]
    fn per_data_i_senza_data_vanno_in_fondo_in_entrambe_le_direzioni_logiche() {
        let mut p = small();
        let q = PlanQuery {
            sort: SortKey::Date,
            ..PlanQuery::default()
        };
        assert_eq!(
            names(&p.query(&q, 0, 10)),
            ["A.jpg", "b.jpg", "d.jpg", "c.jpg"]
        );
    }

    #[test]
    fn per_fonte_della_data() {
        let mut p = small();
        let q = PlanQuery {
            sort: SortKey::DateSource,
            ..PlanQuery::default()
        };
        assert_eq!(
            names(&p.query(&q, 0, 10)),
            ["b.jpg", "A.jpg", "d.jpg", "c.jpg"]
        );
    }

    #[test]
    fn per_stato() {
        let mut p = small();
        let q = PlanQuery {
            sort: SortKey::Status,
            ..PlanQuery::default()
        };
        assert_eq!(
            names(&p.query(&q, 0, 10)),
            ["b.jpg", "A.jpg", "d.jpg", "c.jpg"]
        );
    }

    #[test]
    fn filtro_per_stato() {
        let mut p = small();
        let q = PlanQuery {
            status: Some(PlanStatus::Conflict),
            ..PlanQuery::default()
        };
        let page = p.query(&q, 0, 10);
        assert_eq!(names(&page), ["A.jpg"]);
        assert_eq!(page.total, 1);
    }

    #[test]
    fn ricerca_nel_nome_e_nella_destinazione() {
        let mut p = small();
        let nome = PlanQuery {
            text: Some("  B.J ".into()),
            ..PlanQuery::default()
        };
        assert_eq!(names(&p.query(&nome, 0, 10)), ["b.jpg"]);
        let dest = PlanQuery {
            text: Some("2023/01".into()),
            ..PlanQuery::default()
        };
        assert_eq!(names(&p.query(&dest, 0, 10)), ["A.jpg"]);
    }

    #[test]
    fn finestra_con_offset_e_limite_e_totale_completo() {
        let mut p = small();
        let page = p.query(&PlanQuery::default(), 1, 2);
        assert_eq!(names(&page), ["b.jpg", "c.jpg"]);
        assert_eq!(page.total, 4);
        assert!(p.query(&PlanQuery::default(), 10, 5).items.is_empty());
    }

    #[test]
    fn escludere_per_id_e_riabilitare() {
        let mut p = small();
        let c = p.set_excluded(&ExcludeTarget::Ids(vec![0, 3, 99]), true);
        assert_eq!(c.excluded, 2);
        let page = p.query(&PlanQuery::default(), 0, 10);
        assert!(page.items.iter().find(|i| i.id == 0).unwrap().excluded);
        let c = p.set_excluded(&ExcludeTarget::Ids(vec![0]), false);
        assert_eq!(c.excluded, 1);
    }

    #[test]
    fn escludere_per_filtro() {
        let mut p = small();
        let q = PlanQuery {
            status: Some(PlanStatus::Duplicate),
            ..PlanQuery::default()
        };
        let c = p.set_excluded(&ExcludeTarget::Matching(q), true);
        assert_eq!(c.excluded, 1);
        assert!(p.rows[3].excluded);
    }

    #[test]
    fn le_cartelle_di_destinazione_contano_solo_cio_che_verra_eseguito() {
        let mut p = small();
        // b.jpg (Ok, 2024/03), A.jpg (Conflict ma con azione Move, 2023/01),
        // d.jpg (Duplicate, non eseguito), c.jpg (senza data).
        let f = p.dest_folders();
        let as_pairs: Vec<(&str, u32)> = f.iter().map(|d| (d.path.as_str(), d.count)).collect();
        assert_eq!(as_pairs, [("2023/01", 1), ("2024/03", 1)]);
        p.set_excluded(&ExcludeTarget::Ids(vec![0]), true);
        let f = p.dest_folders();
        assert_eq!(f.len(), 1);
        assert_eq!(f[0].path, "2023/01");
    }

    #[test]
    fn la_cache_si_riusa_per_la_stessa_richiesta_e_cambia_con_un_altra() {
        let mut p = small();
        let q = PlanQuery::default();
        p.query(&q, 0, 1);
        assert_eq!(p.view.as_ref().unwrap().0, q);
        let q2 = PlanQuery {
            dir: SortDir::Desc,
            ..PlanQuery::default()
        };
        p.query(&q2, 0, 1);
        assert_eq!(p.view.as_ref().unwrap().0, q2);
    }

    #[test]
    fn centomila_righe_restituiscono_solo_la_finestra_richiesta() {
        let rows: Vec<PlanRow> = (0..100_000u32)
            .map(|i| {
                row(
                    i,
                    &format!("IMG_{i:06}.jpg"),
                    Some((
                        2000 + (i % 25) as i32,
                        1 + (i % 12) as u8,
                        1,
                        DateSource::FileName,
                    )),
                    PlanStatus::Ok,
                )
            })
            .collect();
        let mut p = plan(rows);
        let q = PlanQuery {
            sort: SortKey::Date,
            dir: SortDir::Desc,
            ..PlanQuery::default()
        };
        let t = std::time::Instant::now();
        let page = p.query(&q, 50_000, 200);
        eprintln!("prima richiesta su 100000 righe: {:?}", t.elapsed());
        assert_eq!(page.items.len(), 200);
        assert_eq!(page.total, 100_000);
        let t = std::time::Instant::now();
        let page2 = p.query(&q, 50_200, 200);
        eprintln!("pagina successiva (cache): {:?}", t.elapsed());
        assert_eq!(page2.items.len(), 200);
    }
}
