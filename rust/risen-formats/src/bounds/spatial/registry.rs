/// Read-only model of the portal administrator's combined cell array.
/// Supply explicit construction and removal events in observed order.
/// Keys represent cell identity for the duration of the replay.
#[derive(Debug, Clone)]
pub struct PortalCellOrder<K> {
    cells: Vec<K>,
}

impl<K> Default for PortalCellOrder<K> {
    fn default() -> Self {
        Self { cells: Vec::new() }
    }
}

/// An importer call to a cell's portal opening builder.
#[derive(Debug, PartialEq, Eq)]
pub struct PortalLinkRequest<K> {
    pub source: K,
    pub target: Option<K>,
}

/// Requests and diagnostic cases produced for one marker.
#[derive(Debug, PartialEq, Eq)]
pub enum PortalDispatch<K> {
    NoHits,
    Outdoor(PortalLinkRequest<K>),
    Reciprocal([PortalLinkRequest<K>; 2]),
    TooMany(Vec<K>),
}

impl<K: Copy + Eq> PortalCellOrder<K> {
    /// Append the cell, including a repeated identity when supplied.
    pub fn register(&mut self, cell: K) {
        self.cells.push(cell);
    }

    /// Remove the last matching identity and preserve the other entries in order.
    /// Return whether the combined array contained the cell.
    pub fn unregister(&mut self, cell: K) -> bool {
        let Some(index) = self.cells.iter().rposition(|&entry| entry == cell) else {
            return false;
        };
        self.cells.remove(index);
        true
    }

    pub fn cells(&self) -> &[K] {
        &self.cells
    }

    /// Call the supplied intersection test for each registration in order.
    /// Report the calls the importer would request after a complete scan.
    /// Each cell's opening builder determines whether the request creates a portal.
    pub fn dispatch<E>(
        &self,
        mut intersects: impl FnMut(K) -> Result<bool, E>,
    ) -> Result<PortalDispatch<K>, E> {
        let mut hits = Vec::new();
        for &cell in &self.cells {
            if intersects(cell)? {
                hits.push(cell);
            }
        }
        Ok(match hits.as_slice() {
            [] => PortalDispatch::NoHits,
            &[source] => PortalDispatch::Outdoor(PortalLinkRequest {
                source,
                target: None,
            }),
            &[first, second] => PortalDispatch::Reciprocal([
                PortalLinkRequest {
                    source: first,
                    target: Some(second),
                },
                PortalLinkRequest {
                    source: second,
                    target: Some(first),
                },
            ]),
            _ => PortalDispatch::TooMany(hits),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn removal_uses_the_last_match_and_preserves_remaining_order() {
        let mut order = PortalCellOrder::default();
        for cell in [3, 1, 3, 2] {
            order.register(cell);
        }
        assert!(order.unregister(3));
        assert_eq!(order.cells(), [3, 1, 2]);
        assert!(!order.unregister(4));
        assert!(order.unregister(1));
        order.register(1);
        assert_eq!(order.cells(), [3, 2, 1]);
    }

    #[test]
    fn dispatch_retains_call_order_and_checks_the_whole_array() {
        let mut order = PortalCellOrder::default();
        for cell in [3, 1, 2, 4] {
            order.register(cell);
        }
        let choose =
            |selected: &[i32]| order.dispatch(|cell| Ok::<_, ()>(selected.contains(&cell)));
        assert_eq!(choose(&[]), Ok(PortalDispatch::NoHits));
        assert_eq!(
            choose(&[1]),
            Ok(PortalDispatch::Outdoor(PortalLinkRequest {
                source: 1,
                target: None
            }))
        );
        assert_eq!(
            choose(&[2, 3]),
            Ok(PortalDispatch::Reciprocal([
                PortalLinkRequest {
                    source: 3,
                    target: Some(2)
                },
                PortalLinkRequest {
                    source: 2,
                    target: Some(3)
                },
            ]))
        );
        let mut visits = Vec::new();
        let result = order.dispatch(|cell| {
            visits.push(cell);
            Ok::<_, ()>(cell != 4)
        });
        assert_eq!(visits, [3, 1, 2, 4]);
        assert_eq!(result, Ok(PortalDispatch::TooMany(vec![3, 1, 2])));
    }

    #[test]
    fn repeated_identity_produces_two_requests_and_test_failure_propagates() {
        let mut order = PortalCellOrder::default();
        order.register(2);
        order.register(1);
        order.register(2);
        assert_eq!(
            order.dispatch(|cell| Ok::<_, ()>(cell == 2)),
            Ok(PortalDispatch::Reciprocal([
                PortalLinkRequest {
                    source: 2,
                    target: Some(2)
                },
                PortalLinkRequest {
                    source: 2,
                    target: Some(2)
                },
            ]))
        );
        assert_eq!(
            order.dispatch(|cell| if cell == 1 {
                Err("invalid cell")
            } else {
                Ok(true)
            }),
            Err("invalid cell")
        );
    }
}
