# Spec Delta

## Purpose

Add, remove and replace property sets on layer and template entities with native class IDs,
reviewed layouts and dependency checks, leaving unrelated bytes unchanged.

## ADDED Requirements

### Requirement: Navigation inspection preserves exact historical schema frames
Inspection SHALL accept only the reviewed eighteen schema frames across fourteen navigation,
circle and helper classes. Outer class and internal versions SHALL be checked independently
against exact ordered field lists. Date bytes, old fields, missing fields and enum numbers
SHALL remain exact; schema acceptance SHALL NOT authorize edits or imply geometry/runtime validity.

#### Scenario: Inspect historical Navigation or NavPath
- **WHEN** a reviewed frame retains Trail or lacks VisitedNavClusters, water callbacks or OnlyPlayerAsTarget
- **THEN** unchanged writing preserves that exact list and payload without aliases or default insertion

#### Scenario: Invalid navigation schema or value encoding
- **WHEN** headers, version/list combinations, class payloads or typed values are malformed or unreviewed
- **THEN** strict inspection refuses without rewriting original bytes or repairing dependent geometry

### Requirement: GuideWalkMode diagnostics preserve authored modes

The navigation survey SHALL report the stored enum by authored frame and verify complete
type-5 v40 Navigation payloads. It SHALL associate saved records with mounted owners where
possible and label those modes as authored. The planner SHALL refuse GuideWalkMode replacements
without a reviewed guide activation and actor policy.

#### Scenario: Inspect authored and saved Navigation
- **WHEN** a mounted Navigation set stores GuideWalkMode and a v40 Navigation record refers to its owner
- **THEN** the report identifies the authored mode and verifies the saved frame that omits the mode

#### Scenario: Change the guide mode of a mounted actor
- **WHEN** a donor changes GuideWalkMode to another enum member
- **THEN** planning refuses without producing a changed document

### Requirement: StartPosition diagnostics distinguish stored owner positions

The navigation survey SHALL compare exact StartPosition component bits from authored
properties and v40 Navigation records. It SHALL compare matched saved records with the
mounted owner's world position and report unmatched saved owners separately.

#### Scenario: Inspect a saved nonzero start position
- **WHEN** a v40 record stores a nonzero StartPosition for a matched layer owner
- **THEN** the report compares the stored vector with both the authored field and the mounted world position

#### Scenario: Replace a mounted Navigation start position
- **WHEN** a donor substitutes a different finite StartPosition
- **THEN** planning refuses without producing a changed document

### Requirement: Last usable position diagnostics report the recorded area

The navigation survey SHALL report the exact last usable position compared with the authored
field and mounted owner coordinates. It SHALL retain the distinction between a resolved zone,
a resolved path, an absent area proxy and a present unresolved proxy.

#### Scenario: Inspect a saved last usable position without an area
- **WHEN** a v40 record has a finite position and an absent last area proxy
- **THEN** the survey reports the stored position and its absent area together

#### Scenario: Replace only the last usable position
- **WHEN** a donor substitutes a different finite last usable position
- **THEN** planning refuses without producing a changed document

### Requirement: NavOffset diagnostics keep poses and directions paired

The navigation survey SHALL report ordered pose and direction counts and the raw direction
codes by index. It SHALL report circular mode and compare cached helper results with authored
results. It SHALL relate cached Interaction rows by the complete entity ID.

#### Scenario: Inspect a cached NavOffset owner with an Interaction set
- **WHEN** the owner's full ID occurs in the cached Interaction rows
- **THEN** the report identifies the binding and keeps the helper result separate

#### Scenario: Change a NavOffset pose, direction or circle flag
- **WHEN** a donor changes offset geometry, array pairing, direction values or the circular mode
- **THEN** planning refuses without producing a changed document

### Requirement: FreePoint diagnostics retain compiled results and Interaction bindings

The navigation survey SHALL compare authored and cached FreePoint test results by full
owner ID. It SHALL retain raw result codes and report the final cached area binding
from ordered Interaction rows for the same owner. It SHALL distinguish an empty
binding, an Interaction without a cached row and an owner without Interaction.

#### Scenario: Compare the results and area bindings of compiled FreePoints
- **WHEN** a cache contains FreePoint results and Interaction bindings
- **THEN** the survey counts authored-to-cached transitions and groups final area bindings by cached result

#### Scenario: Change a FreePoint result or set membership
- **WHEN** a layer or template edit replaces the result, adds the set or removes the set
- **THEN** planning refuses pending a reviewed owner, registration and navigation dependency policy

### Requirement: Collision-circle diagnostics compare authored flags and cached obstacles

The navigation survey SHALL report the authored EnabledAsObstacle values by document type
and selected world. It SHALL compare cached circles by full owner ID and count their
links and cluster records even when a mounted owner is absent.

#### Scenario: Inspect a cached circle with an absent owner
- **WHEN** a cached circle links to a zone and its full owner ID has no mounted match
- **THEN** the report retains the circle index and ID and counts its zone link

#### Scenario: Toggle the authored obstacle flag
- **WHEN** a donor changes EnabledAsObstacle in a layer or template
- **THEN** planning refuses pending a reviewed policy for registration and its dependent cache records

### Requirement: Circle geometry diagnostics compare paired arrays in world coordinates

The navigation survey SHALL report the authored CircleCount and the ordered Offset and Radius
array lengths. It SHALL compare cache records with the world coordinates and scaled radii
calculated from matched owners. An array length mismatch SHALL identify the owner and both shapes.

#### Scenario: Compare a cached circle with its mounted owner
- **WHEN** the full owner ID matches and the ordered arrays have equal lengths
- **THEN** the report compares the projected offset components, scaled radii and owner height independently

#### Scenario: Resize or reshape the authored circle arrays
- **WHEN** a donor changes the count, default radius, offsets or radii on a layer or template
- **THEN** planning refuses the replacement, including a resize with matching authored array lengths

### Requirement: Circle area diagnostics distinguish authored proxies and cached areas

The navigation survey SHALL report authored Type codes and ZoneEntityProxies array shapes.
It SHALL identify each cached area ID as a zone, a path or an unresolved record.
It SHALL compare complete IDs with mounted areas, zone topology and both endpoints of each
cluster link. It SHALL preserve the separate cached type code.

#### Scenario: Inspect a cached circle with areas and an empty authored array
- **WHEN** the mounted circle has no authored area proxies and the cache contains derived area IDs
- **THEN** the report retains both observations and checks zone reciprocity and cluster membership

#### Scenario: Replace a circle type or area proxy array
- **WHEN** a donor changes the Type code or the ZoneEntityProxies array in a layer or template
- **THEN** planning refuses the edit pending a reviewed dependency policy

### Requirement: Dynamic-circle diagnostics distinguish authored radius and zone obstacle size

The navigation survey SHALL report the authored Radius bits, the radius-only creation gate,
the calculated zone obstacle radius and the Navigation and CharacterMovement peers.
It SHALL compare layer radius bits with resolved creators and count type-6 tags separately
from Navigation payloads in the indexed saves.

#### Scenario: Inspect a dynamic circle below the zone creation threshold
- **WHEN** a mounted set stores a finite radius at or below 30 cm
- **THEN** the report retains that radius and reports that it fails the zone circle's radius gate

#### Scenario: Replace a dynamic-circle radius
- **WHEN** a layer or template donor changes Radius
- **THEN** planning refuses pending a reviewed actor, creator and runtime dependency policy

### Requirement: Compiled navigation grids expose ordered cell candidates

XNAV v6 inspection SHALL decode bounded columns and cells, ordered zone and path entity
proxies, and the six spatial parameters. It SHALL preserve proxy metadata and the
remaining graph bytes. Cell lookup SHALL use the native indexed branch's X/Z order,
single-precision truncation and clamping for supported geometry.

#### Scenario: Inspect a compiled grid near a cell boundary
- **WHEN** the caller supplies a finite world X/Z position and a usable grid
- **THEN** inspection returns the indexed cell and both ordered candidate lists
- **AND** the results remain candidates for later entity and geometry checks

#### Scenario: A grid prefix is malformed or has an unreviewed marker
- **WHEN** counts exceed the available bytes, proxy framing is invalid or the reviewed prefix is truncated
- **THEN** inspection refuses without changing the archive

### Requirement: Compiled navigation geometry preserves cached records

XNAV v6 inspection SHALL read the negative-zone, collision-circle and preferred-path
geometry after the spatial grid. It SHALL associate the separate negative-zone and
preferred-path metadata by ordinal position. It SHALL preserve record order, IDs with
metadata, float bits and all bytes after the reviewed geometry. Inspection SHALL keep
cached counts and bindings independently of the mounted project.

#### Scenario: Compare cached geometry with mounted owners
- **WHEN** cached and mounted record counts or bindings differ
- **THEN** inspection returns the original cached records for comparison
- **AND** an unchanged reconstruction preserves the exact archive bytes

#### Scenario: Cached geometry framing is invalid
- **WHEN** paired record counts differ, a marker or winding byte is unreviewed, or the reviewed geometry is truncated
- **THEN** geometry inspection refuses and spatial grid inspection remains available

### Requirement: Negative-zone diagnostics relate polygon inputs to compiled area bindings

The navigation survey SHALL compare the authored stake count, radius, center, winding,
zone proxy and test result with the compiled record for the same full owner ID.
It SHALL project the authored points and center through the owner matrix and verify
the reciprocal links between the compiled polygons and navigation zones.

#### Scenario: The authored negative-zone proxy differs from the compiled area
- **WHEN** the compiled record uses a different area ID for the same polygon owner
- **THEN** the survey reports the difference and checks the compiled ID against the zone topology

#### Scenario: Replace one of the negative-zone fields
- **WHEN** a donor changes the points, radius, center, winding, zone proxy or test result
- **THEN** planning refuses pending review of the geometry and compiled area dependencies

### Requirement: Preferred-path diagnostics preserve ordered point and radius pairs

The navigation survey SHALL compare the authored point and point-radius arrays by position.
It SHALL compare the projected points and center, both sets of radii, test result and
zone proxy with the compiled record for the same full owner ID. It SHALL verify reciprocal
compiled links and retain differences in area IDs or metadata.

#### Scenario: Compare a compiled preferred path with its mounted layer
- **WHEN** the compiled and mounted owners share the same full ID
- **THEN** the survey compares each coordinate and radius and verifies the matching link from the compiled zone

#### Scenario: Change preferred-path geometry or derived fields
- **WHEN** a layer or template donor changes a field or resizes one or both arrays
- **THEN** planning refuses pending a reviewed geometry, blocker and runtime routing policy

### Requirement: NavPath geometry diagnostics distinguish endpoint samples and compiled bindings

The navigation survey SHALL preserve the ordered NavPath point/radius pairs and
replay the center and lateral positions at each endpoint. It SHALL compare each
position with the compiled grid candidates and verify the graph's reciprocal
path and zone incidence by full ID. It SHALL report authored and compiled
endpoint ID differences separately from candidate membership.

#### Scenario: Compare a compiled transition with its mounted endpoint samples
- **WHEN** the compiled path and mounted owner share a full ID
- **THEN** the survey reports whether the bound zone appears in each sampled cell and verifies the graph incidence

#### Scenario: Change a NavPath point, radius or endpoint
- **WHEN** a donor changes geometry, resizes the arrays or replaces an endpoint proxy, center or margin
- **THEN** donor planning refuses the change

#### Scenario: Compare the compiled center and margins of a NavPath endpoint
- **WHEN** the cached endpoint and mounted path are resolved by full ID and side
- **THEN** the survey compares the raw bits of all three vectors and checks the cached center against the graph position
- **AND** it reports whether each vector can be produced by the corresponding stretch within the reviewed distance range

#### Scenario: Replay endpoint crossings with known zone associations
- **WHEN** the endpoint binding resolves and its mounted zone polygon and cached exclusions are available
- **THEN** the diagnostic checks the reciprocal compiled exclusion links by full property ID
- **AND** it computes the first outer crossing and checks the original stretch against each linked exclusion cylinder
- **AND** it uses the nearest eligible exclusion contour when that crossing shortens the stretch
- **AND** it compares the emitted center and margins with the compiled vectors

#### Scenario: Preview a move on a two-point Testlevel path with stable bindings
- **WHEN** a local horizontal endpoint move preserves the reviewed zone bindings and grid cells and passes the cached circle check
- **THEN** the preview recomputes the intersection vectors, graph positions and affected reciprocal weights
- **AND** the candidate cache round-trips in memory with exact reversal and byte preservation outside those records

#### Scenario: Refuse a change to reviewed preview dependencies
- **WHEN** the move changes path cells or an endpoint sample loses its unique bound zone
- **THEN** the preview refuses the candidate

#### Scenario: Preview a World endpoint move on compiled inputs
- **WHEN** a two-point path retains its registered cells, matching zone IDs and world and segment height limits
- **THEN** the preview checks the endpoint samples against the registered cell zones and linked exclusions
- **AND** it refuses paths with cached Interaction or collision-circle consumers or a path in the verified Door observations
- **AND** it validates the intersections and reciprocal graph weights in an in-memory cache rewrite

#### Scenario: Replay both reviewed Monastery endpoint moves in World
- **WHEN** the stock game loads both reviewed paths in compiled-data mode
- **THEN** the runtime check confirms that the full zone IDs stay equal before, during and after each temporary move
- **AND** it compares each native crossing distance with the preview and checks the stock points and compiled vectors after restoration
- **AND** it checks the loaded Door sets and the reciprocal path bindings for Door owners

#### Scenario: Stage the verified Testlevel endpoint move
- **WHEN** the save check uses the reviewed 25 cm Testlevel fixture and its matching XNAV
- **THEN** the staged layer contains the new first point, the six derived vectors and refreshed bounds
- **AND** the staged XNAV contains the same vectors, the two projected graph positions and six directed weights
- **AND** the writer targets the decoded path and node records and verifies the complete reciprocal edge sets from the mounted factors
- **AND** the two outputs share one backup and restore exactly

#### Scenario: A paired Testlevel fixture save or restore encounters a conflict
- **WHEN** a destination changes before save or a later version supersedes an output before restore
- **THEN** the isolated check verifies that the conflict leaves both destinations as found
- **AND** an injected write failure at either destination restores the previous pair

#### Scenario: Load the verified Testlevel pair
- **WHEN** the retail game loads Testlevel with the paired fixture overrides
- **THEN** the runtime check compares both point vectors with the staged layer and verifies the compiled-data flag
- **AND** it compares the network index and all six intersection vectors with XNAV and restores both installed paths

#### Scenario: Compare door bindings on the stock and edited Testlevel path
- **WHEN** the fixture retains its two Door owners after a paired load
- **THEN** the runtime check compares both resolved path IDs, the reciprocal door and the compiled Interaction row
- **AND** it checks the segment and recomputed threshold against the projection from the reciprocal owner's world bounds

### Requirement: The reviewed Testlevel endpoint move saves the layer and XNAV together

The editor SHALL expose the 25 cm local-X move of the first endpoint on the
reviewed Testlevel NavPath. It SHALL require the verified world registrations,
layer and template inputs and the original compiled navigation cache.

#### Scenario: Plan the verified move against the matching Testlevel inputs
- **WHEN** the stock inputs match the reviewed Testlevel snapshot
- **THEN** the editor checks the blue door's compiled Interaction binding and the reciprocal temple gate's threshold for both positions
- **AND** it replays both zone contours and compares the six original intersection vectors with XNAV bit for bit
- **AND** it recomputes the six intersection vectors from the moved path and its bound zone contours
- **AND** it writes the new point, bounds, vectors, two transition positions and six weights as the verified layer and XNAV pair
- **AND** both files share one backup and restore together

#### Scenario: The reviewed inputs or crossing replay differ
- **WHEN** the effective world registration, a dependent layer or template, or XNAV differs from the reviewed input
- **OR** the replayed stock intersections differ from XNAV
- **THEN** the editor refuses before writing either output
- **AND** it checks the mounted reference and registry snapshots again before applying the paired plan

### Requirement: A reviewed Monastery endpoint move saves the World layer and XNAV together

The editor SHALL plan a 25 cm local-X move of the first endpoint of either
reviewed two-point path in `Monastery_Nav.lrent` or of both paths together.
It SHALL select an individual path by full property ID and require the reviewed
stock World registrations, layers, referenced templates and XNAV.

#### Scenario: Save one reviewed Monastery move
- **WHEN** the stock inputs match the reviewed World snapshot and the path keeps its registered cell and both zone bindings
- **THEN** the editor checks for cached Interaction and collision-circle bindings and replays the stock and edited zone intersections, including linked exclusions
- **AND** it updates the selected path point, bounds, six intersections, two graph node positions and affected reciprocal weights in a paired plan
- **AND** it rechecks the mounted baseline before saving both files under one backup

#### Scenario: Save both reviewed Monastery moves together
- **WHEN** the editor plans both moves from the matching stock World snapshot
- **THEN** it recalculates both paths and their graph records before preparing a single layer and XNAV pair
- **AND** the outputs match all byte changes of the two verified single moves and preserve every other byte
- **AND** the combined pair shares one backup and restores both paths together

#### Scenario: Load and restore each World pair
- **WHEN** the game loads a reviewed pair in compiled-data mode
- **THEN** runtime readback matches the staged point, cache network index and six intersections of each changed path and of any stock control path
- **AND** restoring the pair recovers the effective stock layer and XNAV together

#### Scenario: Refuse unreviewed or superseded inputs
- **WHEN** the full property ID, stock layer, cache or mounted dependencies differ from the reviewed profile
- **THEN** the editor refuses before writing either file

### Requirement: NavPath diagnostics distinguish world and segment height checks

The navigation survey SHALL reconstruct the world height band from the ordered
vertices, owner matrix and authored tolerances. It SHALL match compiled graph
transitions to the full mounted path ID and report in-band and priority results.
It SHALL evaluate the segment height gate against local endpoint heights and
preserve the original height settings.

#### Scenario: An inner-area flag is set for a query outside a local segment band
- **WHEN** a local height probe is above or below the segment edges and the corresponding outer flag is clear
- **THEN** the segment height gate accepts the probe through the inner flag

#### Scenario: Change NavPath height settings through donor replacement
- **WHEN** a layer or template donor changes a height tolerance, inner-area flag or UnlimitedHeight
- **THEN** planning refuses pending a reviewed routing and mounted dependency policy

### Requirement: NavZone diagnostics preserve height bands and horizontal containment

The navigation survey SHALL project the ordered zone vertices through the owner
matrix and reproduce the native height bands with the authored top and bottom
tolerances. It SHALL distinguish the signed distance, in-band flag and selected
priority flag. It SHALL associate compiled transition positions with the mounted
zone by full ID and report horizontal containment separately.

#### Scenario: Compare a transition on the zone's horizontal boundary
- **WHEN** a compiled transition projects to the polygon boundary in the zone's local frame
- **THEN** diagnostics report the boundary case and the independent height and priority results

#### Scenario: Change NavZone geometry or height settings
- **WHEN** a layer or template donor changes the shape, tolerances or inner-area priority flags
- **THEN** planning refuses pending a reviewed containment and compiled dependency policy

### Requirement: Compiled zone topology exposes ordered geometry links

XNAV v6 inspection SHALL read each zone's property-set proxy, navigation test result,
navigation network index and three ordered index lists. It SHALL pair the test results
and zone records by ordinal position. It SHALL preserve proxy metadata, repeated links
and the bytes following the reviewed records. Each geometry index SHALL be checked
against the length of its corresponding decoded cache list.

#### Scenario: Inspect a zone whose linked geometry owner is absent from the mounted layer
- **WHEN** the cached zone links to an existing geometry record with an unresolved owner
- **THEN** inspection exposes the original link and the geometry record remains available

#### Scenario: A zone topology record has invalid framing or an out-of-range index
- **WHEN** a proxy or string-table reference is unreviewed, array framing is invalid or a link exceeds its decoded cache list
- **THEN** zone topology inspection refuses and geometry inspection remains available

### Requirement: Compiled circle clusters preserve area-keyed adjacency

XNAV v6 inspection SHALL expose the source circle index and the ordered groups of
area IDs and neighbor indices. It SHALL bound source and neighbor indices against
the decoded circle geometry. It SHALL preserve complete area IDs, empty lists,
repeated records and links, and the bytes following the cluster block.

#### Scenario: Inspect linked circles that share an area
- **WHEN** the cache contains direct neighbors for a circle
- **THEN** inspection returns the stored neighbors in order without adding transitive links

#### Scenario: A circle cluster record is malformed
- **WHEN** the record has an out-of-range circle index, invalid array framing or truncated data
- **THEN** cluster inspection refuses and zone topology inspection remains available

### Requirement: Compiled paths preserve cached intersection properties

XNAV v6 inspection SHALL pair path test results with topology records by position.
Each record SHALL expose the path property-set proxy, navigation network index and
the center and margins for each of the two zone intersections. Inspection SHALL
preserve float bits, proxy metadata, order and the bytes following the path block.

#### Scenario: Cached intersections differ from authored values
- **WHEN** the cached path resolves to a mounted path with different intersection values
- **THEN** inspection exposes the cached values for comparison with the mounted values
- **AND** reconstructing the unchanged cache preserves the original bytes

#### Scenario: The path topology cannot be decoded
- **WHEN** paired counts differ, a proxy is unreviewed or the path block is truncated
- **THEN** path inspection refuses and circle cluster inspection remains available

### Requirement: Compiled Interaction bindings preserve ordered proxy pairs

XNAV v6 inspection SHALL expose the ordered Interaction and navigation area proxy pairs.
It SHALL preserve both class indices, entity IDs with metadata, empty proxies, repeated
rows and all following bytes. It SHALL expose the loader's path flag from the cached area
class independently of whether the area entity resolves.

#### Scenario: The cache repeats an Interaction or supplies an empty area
- **WHEN** the same Interaction occurs in more than one row, or either proxy is empty
- **THEN** inspection returns each original row in order and reconstruction preserves the exact cache bytes

#### Scenario: A binding has invalid framing
- **WHEN** a count, proxy version, presence byte or class reference is invalid or the reviewed block is truncated
- **THEN** binding inspection refuses and path topology inspection remains available

### Requirement: Compiled navigation helper results preserve raw values

XNAV v6 inspection SHALL expose the ordered FreePoint and NavOffset test-result records
with their respective property-set proxies. It SHALL preserve entity IDs, proxy metadata,
raw test-result numbers and all bytes after the two arrays.

#### Scenario: The cache contains a different or unnamed helper result
- **WHEN** a cached result differs from the mounted property or lacks an enum label
- **THEN** inspection exposes its original number and reconstruction preserves the exact cache bytes

#### Scenario: A helper result record has invalid framing
- **WHEN** an array, proxy or string-table reference is invalid or the reviewed block is truncated
- **THEN** helper result inspection refuses and Interaction binding inspection remains available

### Requirement: The compiled area graph preserves ordered incidence and weighted edges

XNAV v6 inspection SHALL expose the area proxies, their ordered node indices, transition node
positions and area proxies, and the ordered adjacency list for each node. It SHALL preserve
position and cost bits, edge flags, padding and proxy metadata. It SHALL check area indices and
edge targets against the decoded nodes and require one adjacency list per node.

#### Scenario: Two nodes share both a zone and a path
- **WHEN** the cache stores zone and path edges between the same nodes
- **THEN** inspection exposes both edges with their original order, flags, costs and padding

#### Scenario: The graph has invalid framing or a dangling index
- **WHEN** an area or edge references a node outside the node array or the graph framing is invalid
- **THEN** area graph inspection refuses and helper test-result inspection remains available

### Requirement: Graph diagnostics compare cached and mounted inputs separately

Graph diagnostics SHALL compare cached node positions with both cached intersection centers
and mounted centers under the same mounted world matrix. It SHALL compare cached zone edge
costs using each position source and the mounted zone cost factor. It SHALL use the mounted
path points and path cost factor for path edge costs. It SHALL retain the cached incidence
and report differences in the mounted endpoint IDs.

#### Scenario: The cache and mounted layer disagree about an endpoint
- **WHEN** the layer has a different intersection center or zone ID
- **THEN** diagnostics retain both observations and the weights computed on the cached graph are reported with their input positions

#### Scenario: Preview reviewed path factors on matching graph inputs
- **WHEN** an ordinary mounted path has a resolved creator, matching endpoint IDs and positions, and two reciprocal edges with the expected baseline weight
- **THEN** diagnostics compute the stock alternatives from the local segment lengths and verify in-memory readback and reversal of the two cost fields
- **AND** the mounted layer and navigation archive retain their original bytes

#### Scenario: Preview zone factors on matching transition inputs
- **WHEN** an ordinary mounted zone has matching transition IDs and positions and two reciprocal zone edges for every distinct node pair
- **THEN** diagnostics compute both stock alternatives from the distances between graph positions and verify in-memory readback and reversal
- **AND** the path edges and all other archive bytes are preserved

### Requirement: A reviewed path cost replacement saves its layer and XNAV together

The editor SHALL allow a stock factor of 1, 3, 3.5 or 10 on one mounted path with matching
authored and cached graph inputs. The layer SHALL retain all bytes outside the factor.
The cache SHALL retain all bytes outside the two reciprocal path weights. The plan SHALL
recheck the cache, reference sources and world registration before writing. Both files
SHALL use one backup and return to their prior state if a write fails.

#### Scenario: Save an eligible path with a different stock factor
- **WHEN** the mounted sources and outputs still match their baselines
- **THEN** the layer and its selected-world XNAV are saved and can be restored together

#### Scenario: A layer, cache or registry baseline changes
- **WHEN** the final save finds a stale mounted input or output destination
- **THEN** it refuses before creating backups or writing either output

### Requirement: A reviewed zone cost replacement saves its layer and XNAV together

The editor SHALL allow a stock factor of 1, 10 or 100 on one ordinary mounted AIZone/NavZone
pair with a resolved creator. It SHALL bind the selected world's grid, topology and graph
to the full zone property ID. It SHALL match the mounted endpoint IDs and both projected
centers to the graph position of each transition. It SHALL verify the exact baseline
weights and one edge in each direction for every distinct pair of zone nodes.

#### Scenario: Change the factor of a zone with matching transition inputs
- **WHEN** the mounted sources and output destinations still match their baselines
- **THEN** the layer changes only in CostFactor and XNAV changes only in the zone's reciprocal weight fields
- **AND** the layer and XNAV share one backup and can be restored together

#### Scenario: A zone has inconsistent incidence or a transition source changes
- **WHEN** incidence or the reciprocal edge set differs, or a final save detects a changed mounted input
- **THEN** the plan refuses before writing either file

#### Scenario: One output fails during the write
- **WHEN** a paired layer and cache write fails on either output
- **THEN** the document transaction restores both destinations to their prior state

### Requirement: Path target-flag diagnostics preserve the authored frame

The navigation survey SHALL report `OnlyPlayerAsTarget` as absent on v42 and as the stored
boolean on v43. It SHALL match mounted path property IDs across the XNAV grid, topology and
graph. It SHALL verify in-memory reversal of the existing v43 boolean without rewriting
mounted data or adding the field to v42.

#### Scenario: A restricted path appears in the compiled graph
- **WHEN** a mounted v43 path has a true flag and its full property ID is found in XNAV
- **THEN** the survey attributes the restriction to the layer and counts it in the matching grid, topology and graph totals

#### Scenario: A historical path omits the flag
- **WHEN** a mounted path uses the v42 frame
- **THEN** the survey reports an absent authored field and preserves the original frame

### Requirement: Reviewed attack paths allow one target-flag replacement

The editor SHALL allow either boolean on an existing v43 World layer NavPath with the
matching stock low or high attack-path creator. The layer SHALL retain every byte outside
the flag. The editor SHALL refuse v42 recipients, template recipients, set presence
changes and mixed edits. The selected-world XNAV SHALL retain its original bytes.

#### Scenario: Replace the target flag on a reviewed attack path
- **WHEN** the destination has one NavPath set, the proposed donor differs only in the flag, and the full path and endpoint IDs match the mounted cache
- **THEN** the editor can save and restore the layer using the document backup
- **AND** the selected-world XNAV remains byte-identical

#### Scenario: A composed save changes a path dependency
- **WHEN** the final transaction changes the planned field, creator chain, owner envelope, selected registration, endpoint zone binding or cache baseline
- **THEN** saving refuses before writing any file

### Requirement: Label presence requires a compatible creator profile

The navigation survey SHALL count Label and FreePoint presence by creator-chain outcome.
It SHALL compare matching full owner IDs in compiled FreePoint results. The property-set
editor SHALL refuse an independent Label addition or removal because native template
patching can reapply or remove Label according to the source template.

#### Scenario: A Label owner appears in the compiled FreePoint results
- **WHEN** the cached FreePoint has the same full property ID as a layer Label owner
- **THEN** the survey counts the row as a cached FreePoint on that owner

#### Scenario: Preview removal from a Label template and its mounted instances
- **WHEN** the survey resolves an authored Label template and follows its incoming creator and template references
- **THEN** it reports the affected serialized owners, selected worlds, other inbound references and matching cache rows
- **AND** it compares the local callback bounds with and without Label on each owner
- **AND** it removes Label in memory, rereads the proposed documents and verifies exact reversal with every retained property set in its original order

#### Scenario: Preview removal on Hlp_Guard targets used by NPCs
- **WHEN** a serialized NPC GuardPoint references an owner in the reviewed Hlp_Guard family
- **THEN** the survey compares the authored proxy with the full target ID and reports the actual NPC, target pose and common selected world
- **AND** owners that share a name retain distinct IDs

#### Scenario: Preview removal on Hlp_Story quest markers
- **WHEN** the survey previews Label removal on the Hlp_Story template and its instances
- **THEN** it verifies the retained MapInfo bytes and reports each full ID, pose and selected name matches
- **AND** it reports authored actor roles and destination references from the mounted quest archive
- **AND** all affected documents reverse to their original bytes

#### Scenario: Compare the reviewed Hlp_Story removal in both loaded worlds
- **WHEN** the stock and reviewed 29-file removal each load in World and Testlevel
- **THEN** the 169 FreePoints retain their full IDs, names, poses, navigation results and MapInfo values
- **AND** the native quest map resolves and projects the 26 reviewed target links in the same way
- **AND** the five same-name World owners keep the first match and exact order
- **AND** Label follows the variant and the shared template and 28 layers restore from one backup

#### Scenario: Compare the reviewed Hlp_Guard removal in both loaded worlds
- **WHEN** the stock and reviewed nine-file removal each load in World and Testlevel
- **THEN** all 20 FreePoints retain their full IDs, names, poses and stored and fresh navigation results
- **AND** all nine NPC proxies store and resolve the same full target IDs in World
- **AND** the loaded Label follows the variant and all eight layers and the shared template restore from one backup

#### Scenario: Compare both SP_Monastery loads
- **WHEN** the stock world and the paired layer and template removal load in compiled mode
- **THEN** the name lookup used by Teleport and the full owner ID resolve to the same entity in both loads
- **AND** both loads report the same pose, stored FreePoint result, native FreePoint test and area
- **AND** the loaded Label tracks the variant and the layer and template restore together

#### Scenario: Compare the shared SP_Start template in World and Testlevel
- **WHEN** the stock and reviewed three-file edit are each loaded in World and Testlevel
- **THEN** each world's SP_Start resolves to its own full ID
- **AND** SP_EnterBeach and SP_EnterHarbour keep their first lookup and ordered script result for that world
- **AND** each of the ten owners keeps its pose, area and stored and fresh FreePoint results
- **AND** the World layer, Testlevel layer and shared template restore from one backup

#### Scenario: Change Label presence on a FreePoint owner
- **WHEN** a generic property-set edit adds a Label donor or removes the existing Label
- **THEN** planning refuses without producing a changed document

### Requirement: Save the reviewed SP_Monastery Label removal as one pair

The editor SHALL expose a paired Label removal for the stock SP_Monastery
World owner and its direct template. It SHALL require the reviewed layer,
template and XNAV bytes and the single creator link in the selected World.

#### Scenario: Save a matching SP_Monastery pair
- **WHEN** the owner, template, unique name, registry and cached FreePoint binding match the reviewed profile
- **THEN** the editor removes only each Label frame and produces the two byte-verified documents
- **AND** the layer and template share one backup for a staged or installed save

#### Scenario: A dependency changes before applying the pair
- **WHEN** the effective XNAV, project registrations, mounted references or output baselines differ from the opened inputs
- **THEN** the editor refuses before writing either document

### Requirement: Add Label back to the reviewed SP_Monastery pair

The editor SHALL add Label back to the two verified edited SP_Monastery
documents using the original Label frames from their mounted packed donors.
It SHALL check the same world, creator, name and XNAV dependencies as the
paired removal and check both donors again at save time.

#### Scenario: Both edited documents and their packed donors match
- **WHEN** the mounted layer and template match the reviewed removal and each has its verified packed original beneath it
- **THEN** the editor inserts each Label at its original position and produces two byte-identical stock documents
- **AND** one staged or installed transaction saves both documents and lets the caller restore their previous contents together

#### Scenario: An input or donor differs
- **WHEN** only one document has the reviewed removal, a packed donor is missing, or a donor's bytes differ before applying the plan
- **THEN** the editor refuses before writing either document

### Requirement: Remove Label from the reviewed SP_Harbour template and both World instances

The editor SHALL support paired Label removal from the stock SP_Harbour
template and its two World instances, SP_Harbour and SP_Sound. It SHALL require
exactly those two creator links, unique name bindings, the reviewed source bytes
and the matching World XNAV FreePoint rows.

#### Scenario: Save and load the reviewed SP_Harbour pair
- **WHEN** the stock bindings and all document and cache inputs match the reviewed profile
- **THEN** one transaction removes three Label frames from the layer and template
- **AND** the two documents match the bytes verified by the retail load and restore together from one backup
- **AND** both loaded names resolve to the same full IDs as stock with the same poses, stored and fresh FreePoint results and area bindings

#### Scenario: The reviewed family or its mounted dependencies change
- **WHEN** another instance references the template, a name no longer resolves uniquely, or a mounted input changes before saving
- **THEN** the editor refuses before writing either document

### Requirement: Add Label back to the reviewed SP_Harbour pair

The editor SHALL add the three original Label frames back to the exact edited
SP_Harbour pair using the stock layer and template mounted beneath the edits.
It SHALL recheck both packed donors along with the selected world, creator
links, names and XNAV before saving.

#### Scenario: Restore the stock pair from the packed donors
- **WHEN** the edited layer and template and both packed donors match the reviewed files
- **THEN** one staged or installed transaction produces both byte-identical stock documents from the donor frames
- **AND** one backup restores both inputs to that transaction

#### Scenario: A removal is partial or a donor is unavailable
- **WHEN** either owner still has Label, a packed donor is absent, or a donor changes before saving
- **THEN** the editor refuses before writing either document

### Requirement: Edit Label presence for the reviewed SP_Don template and its ten World owners

The editor SHALL remove Label from the exact stock SP_Don template and all ten
of its World owners in one layer and template transaction. It SHALL offer the
reverse operation for the verified edited pair using all eleven original Label
frames from its packed donors. Both operations SHALL require the unique owner
names, precisely ten creator links, the selected World and the reviewed XNAV.

#### Scenario: Load the reviewed removal
- **WHEN** both files have the reviewed Label removal and the game loads World with the stock XNAV
- **THEN** the ten name lookups still resolve to the same full IDs and poses as stock
- **AND** their cached and fresh FreePoint results are 0 and their areas match stock

#### Scenario: Save or reverse both documents
- **WHEN** the mounted inputs match either reviewed state and the required dependencies remain valid
- **THEN** the layer and template match the exact reviewed output bytes and share one backup
- **AND** the reverse operation verifies both packed donors again at save time

#### Scenario: Another instance references the template
- **WHEN** an eleventh creator link appears before or after planning
- **THEN** the editor refuses before writing either document

### Requirement: Save the three reviewed World start-point Label edits together

The editor SHALL support one transaction for the shared World layer and the
SP_Monastery, SP_Harbour and SP_Don templates. The operation SHALL remove
Label from all thirteen owners and their three templates, or add back all
sixteen original frames from the four mounted packed donors. It SHALL check
the exact input and output bytes, the World cache and each creator and name
binding.

#### Scenario: Save and load the combined removal
- **WHEN** the stock layer, three templates and dependencies match the verified sources
- **THEN** one transaction saves the four verified outputs and records one backup
- **AND** the retail load retains all thirteen names, full IDs, poses, zones and cached and fresh FreePoint results

#### Scenario: Reconstruct the stock documents
- **WHEN** the effective documents match the verified combined removal and all donors match
- **THEN** the editor saves four byte-identical stock documents and can restore the four edited inputs from one backup

#### Scenario: A dependency changes before saving
- **WHEN** a mounted document, cache entry, destination or required packed donor differs from the plan
- **THEN** the editor refuses before writing any of the four files

### Requirement: Save the reviewed SP_Start Label edit across both worlds

The editor SHALL remove Label from the reviewed SP_Start template and its six
World and four Testlevel instances in one transaction. The reverse operation
SHALL recover the original Label frames from all three packed documents. Both
operations SHALL require the exact reviewed input and output bytes, the ten
creator links, the reviewed name bindings and both selected-world XNAV caches.

#### Scenario: Save the shared removal
- **WHEN** both layers, the shared template, their world registrations and both XNAV caches match the reviewed inputs
- **THEN** the editor produces the same three files as the retail fixture and records one backup

#### Scenario: Restore Label in both worlds
- **WHEN** the three mounted documents match the reviewed removal and the three packed originals match
- **THEN** the editor reconstructs the stock documents byte for byte and can restore all three edited inputs from one backup

#### Scenario: A dependency changes before the shared save
- **WHEN** a mounted input, creator link, name binding, world registration, cache, destination or required packed donor changes
- **THEN** the editor refuses before writing any output

### Requirement: Save the reviewed Hlp_Guard Label edit in both worlds

The editor SHALL remove Label from the reviewed Hlp_Guard template and its
20 instances in one transaction. It SHALL restore Label from the original
packed copies of all eight layers and the shared template. Both operations
SHALL require the exact reviewed document bytes, the selected world for
each layer, both XNAV inputs, all 20 creator links and the nine exact NPC
GuardPoint bindings.

#### Scenario: Save the reviewed removal
- **WHEN** the stock template, eight layers and their dependencies match the reviewed inputs
- **THEN** the editor produces the nine files used in the retail comparison and records one backup

#### Scenario: Reconstruct the stock files
- **WHEN** the nine mounted documents match the verified removal and all nine packed originals match
- **THEN** the editor reconstructs the nine stock documents byte for byte and can restore the nine edited inputs together

#### Scenario: A required binding or input changes
- **WHEN** a creator link, NPC GuardPoint source or target, selected world, cache, effective document, destination or packed donor changes
- **THEN** the editor refuses before writing any of the nine outputs

### Requirement: Save the reviewed Hlp_Story Label edit in both worlds

The editor SHALL stage or save Label removal on the reviewed Hlp_Story template
and its 169 instances in one 29-document transaction. It SHALL require the
reviewed document bytes, full creator links, selected-world name matches,
both XNAV caches and the mounted quest archive. It SHALL recheck these
dependencies and all destination baselines before writing.

#### Scenario: Save the reviewed Hlp_Story removal
- **WHEN** the template, 28 layers and mounted dependencies match the reviewed inputs
- **THEN** all 29 outputs match the files used in the retail comparison and share one backup

#### Scenario: Put Label back without losing the pre-edit Game_Start_Dyn contents
- **WHEN** the mounted documents match the reviewed removal and the required packed donors match
- **THEN** restore the three Label frames on Game_Start_Dyn by full owner ID while preserving its other bytes
- **AND** recover the exact byte streams of all 29 pre-edit documents and keep a single backup for rollback

#### Scenario: A reviewed Hlp_Story dependency changes
- **WHEN** the mounted quest archive, XNAV cache, creator link, name binding, document, destination or packed donor changes
- **THEN** refuse before writing any of the 29 outputs

### Requirement: NavHelper link inspection retains the two authored proxies

The navigation survey SHALL report the two NavHelper proxies independently. It SHALL
retain their wire versions, GUIDs and property ID metadata. It SHALL report target
resolution, selected-world registration, creator value comparisons and compiled
Interaction rows keyed by the full layer owner ID.

#### Scenario: Inspect a door with a navigation marker reference
- **WHEN** the first proxy resolves to a mounted marker
- **THEN** the survey reports the marker's layer, selected worlds and world position
- **AND** any compiled Interaction rows describe the door's separate Interaction peer

#### Scenario: Inspect a loaded door in World
- **WHEN** a loaded door carries Door and NavHelper
- **THEN** the live probe reads both proxies and the path stored on Door
- **AND** it reports the native marker query result and the reciprocal door of a resolved NavPath
- **AND** loaded doors in enabled and disabled sectors are eligible

#### Scenario: Query a stock marker directly
- **WHEN** a loaded World entity named `Nav_Path_Door_Helper` carries Billboard
- **THEN** the live probe returns its full ID, world position and native area result
- **AND** it uses the same marker query arguments as the door compiler

#### Scenario: Compare a marker on the door's current path
- **WHEN** a stock marker resolves to the same full NavPath ID and the path resolves back to the door
- **THEN** the probe reports the current and projected segment index and both float fields as exact bits
- **AND** it counts all loaded Door owners with a matching path GUID or resolved binding
- **AND** the existing path fields retain their original bits

#### Scenario: Compare a marker on another path
- **WHEN** the marker query returns a different path ID
- **THEN** the probe refuses before segment projection

#### Scenario: Change a NavHelper link or its presence
- **WHEN** a donor changes either proxy or a proposal adds or removes the set
- **THEN** planning refuses without producing a changed document

### Requirement: XNAV freshness diagnostics distinguish the header check from session selection

Diagnostics SHALL compare the cached date with the maximum mounted date from the four
reviewed classes. They SHALL report the six count comparisons and the caller's freshness
check behavior independently. They SHALL distinguish loading the cache, recompiling in
memory and reaching the compiler's archive write gate.

#### Scenario: A session starts with a readable cache whose header differs
- **WHEN** the reviewed new-game or saved-game start path passes a caller bypass
- **THEN** the modeled decision attempts to load the readable cache regardless of the date or count differences

#### Scenario: The loaded cache cannot be read on the session path
- **WHEN** the reviewed session path receives a failure result from the cache reader
- **THEN** the modeled decision reaches the in-memory rebuild without a request to write XNAV

### Requirement: AIZone replacement changes only the existing Guild

The editor SHALL allow one existing AIZone replacement on a mounted layer owner with exactly
one AIZone and one NavZone. It SHALL allow Guild values 0, 1, 4, 5 and 6. It SHALL retain the
owner envelope, property-set frames, original string indices, Group, SecurityLevelFunc and
NavZone bytes. It SHALL refuse AIZone addition, removal, template targets and mixed set edits.

#### Scenario: Replace the Guild of an ordinary mounted AIZone
- **WHEN** both records have the reviewed schema and the proposed Guild is a stock value
- **THEN** the planned layer differs only in the Guild number and the compiled XNAV is preserved

#### Scenario: Request another AIZone field or an unsupported Guild value
- **WHEN** the donor changes Group or SecurityLevelFunc or the requested Guild falls outside the profile
- **THEN** planning refuses without a partial edit

### Requirement: Final AIZone saves retain the approved mounted binding

Final save SHALL recheck the planned Guild, owner and ancestor envelopes, original string
bindings, retained peers, resolved creator chain and unique selected world registration in the
merged transaction. It SHALL verify the effective navigation cache bytes of the selected world.
It SHALL refuse a changed dependency before writing and use the guarded document save and
restore mechanism.

#### Scenario: Compose a late creator or world-registration change
- **WHEN** the final transaction changes the AIZone's approved creator or selected-world binding
- **THEN** all writes are refused regardless of merge order

### Requirement: PhysicsScene inspection preserves reviewed authored data
Inspection SHALL accept only the reviewed eCPhysicsScene_PS v211 envelope, ten registered
properties in native order, canonical bool, finite float/vector values and u16-only class
payload. Signed stock values and all original bytes SHALL remain unchanged. Schema success
SHALL NOT authorize donor operations, define numeric edit domains or imply runtime compatibility.

#### Scenario: Inspect a stock world physics scene
- **WHEN** a reviewed PhysicsScene is read and written unchanged
- **THEN** all fields, including BounceTreshold=-2, wrappers and class payload remain byte-identical

#### Scenario: Unreviewed physics-scene framing or values
- **WHEN** a version, field list/type/encoding or class payload differs from the reviewed schema
- **THEN** strict inspection refuses without rewriting or filling in native defaults

### Requirement: PhysicsScene replacements change only vertical initial gravity
One existing eCPhysicsScene_PS MAY be replaced on a reviewed layer World_MCP. Both old/new
GravityVector SHALL have finite Y in -981..0 cm/s² and zero X/Z; X/Z bits SHALL stay exact.
The other nine fields SHALL retain exact native defaults. Raw data, metadata, wrappers,
peers, owner/ancestor geometry, hierarchy, save flags and timestamps SHALL remain unchanged.
Template, presence, mixed-set and unrelated-owner edits SHALL refuse.

#### Scenario: Author weaker initial gravity in a world
- **WHEN** an eligible replacement changes only GravityVector Y within the accepted editor interval
- **THEN** the resulting document differs only in that value and retains all physical/world bindings

#### Scenario: Change another scene parameter or horizontal gravity
- **WHEN** a donor changes physics enablement, FPS, any other frozen field or horizontal vector bits
- **THEN** replacement refuses without changing the original document

### Requirement: Final PhysicsScene saves retain their world owner binding
Changed plans SHALL require a mounted project snapshot, a unique World_MCP and one selected
SysDyn world binding. Before backup/write, installed and standalone composed saves SHALL
recheck source/VFS/registry bindings, exact planned sets, strings and owner/ancestor envelopes.
Schema and offline authoring SHALL NOT imply runtime initialization or old-save compatibility.

#### Scenario: Late source, peer, owner or world-selection change
- **WHEN** a final save differs from the checked scene, retained peers, envelope or world binding
- **THEN** saving refuses atomically before any backup or document output

#### Scenario: Retain dependencies while composing a staged scene
- **WHEN** a valid save includes unchanged registry inputs, appended unused strings or an unrelated document
- **THEN** checked bindings remain exact, saving and readback succeed, and restore recovers the original files

### Requirement: RigidBody inspection separates authored properties from raw state
Inspection SHALL accept only the reviewed eCRigidBody_PS v65 envelope, 13 own registrations
plus inherited PhysicsEnabled, and the exact 86-byte class payload. The four raw state bools
SHALL be canonical; raw vector bits and both 28-byte blocks SHALL remain exact and separate
from authored StartVelocity/StartAngularVelocity. Unknown enum observations SHALL NOT define
an edit domain. Schema acceptance SHALL NOT enable donor operations or imply runtime/save compatibility.

#### Scenario: Inspect a stock rigid body or raw nonfinite state
- **WHEN** the reviewed object is read and written unchanged
- **THEN** all property, state and opaque block bytes are retained without normalization

#### Scenario: Unknown rigid-body framing
- **WHEN** the version, ordered property schema, bool encoding or payload size is unreviewed
- **THEN** strict inspection refuses without rewriting the object

### Requirement: RigidBody replacements change only ordinary-item mass
One existing eCRigidBody_PS v65 set MAY be replaced on a reviewed ordinary Item with Collider
in a layer or template. Only TotalMass MAY change; old/new values SHALL be finite in 0.2..300.
All remaining properties, raw state, framing, peers and owner geometry SHALL remain exact.
PhysicsEnabled SHALL be true, BodyFlag 0 or 126, and raw state flags false. Presence, mixed-set
and special-owner edits SHALL refuse; these limits define the accepted editor profile.

#### Scenario: Change a physical item's authored mass
- **WHEN** an eligible donor changes only TotalMass inside the accepted envelope
- **THEN** replacement retains the remaining 13 properties, all 86 raw bytes, wrappers, metadata, string bindings, peers, poses, bounds and hierarchy without recomputing geometry or cached state

#### Scenario: Change mass on a projectile, actor or special state
- **WHEN** the owner has actor, Animation, Projectile2, Mover, StateGraph or another unreviewed peer/state combination
- **THEN** replacement refuses without modifying the input

### Requirement: Final RigidBody saves retain checked source and physical bindings
Changed plans SHALL require a mounted snapshot, unique owner, supported finite collider geometry
and checked resources; layers SHALL require a unique direct Item/Body/Collider creator. Before
backup/write, composed saves SHALL recheck source/creator frames, strings, owner envelopes and
fresh resource bytes/resolution. Missing, ambiguous or indirect bindings SHALL refuse. Authoring
SHALL NOT propagate or alter timestamps, nor imply runtime or old-save compatibility.

#### Scenario: A late creator, body frame or cooked resource change
- **WHEN** a retained dependency differs at final saving for an installed or standalone target
- **THEN** saving refuses atomically before any backup or output, including changes to owner/ancestor poses, bounds, hierarchy, creator identity/timestamps or retained data

#### Scenario: Author mass explicitly in a template or layer
- **WHEN** a valid offline mass replacement is saved
- **THEN** it does not update related layers/templates or timestamps, and establishes no persistence through template patching or live physics

#### Scenario: Compose an unchanged creator and unused strings with a mass replacement
- **WHEN** the final save also contains an unchanged creator, appended unused strings or unrelated documents
- **THEN** the checked mass replacement remains valid and every retained string binding stays exact

#### Scenario: Verify mounted ordinary-item operations offline
- **WHEN** the complete mounted corpus is checked twice with no-ops, mass changes and forbidden edits
- **THEN** reports match exactly, reverting only mass restores original document bytes, and staged layer/template saves restore without changing mounted inputs

### Requirement: Convert the reviewed Testlevel_Plane crate and its creator together

The paired conversion SHALL accept the reviewed mounted loose Testlevel_Plane layer
and check its active sector, stock creator, body donor, and mesh. It SHALL preserve
the placement identity, pose, bounds, other property sets, and layer hierarchy.
It SHALL save a 25 kg body, Dynamic collider group, and matching Static and Dynamic
boxes in both the placement and a new dedicated creator. The placement SHALL bind
to that creator at its new date. Save the two documents under one backup.

#### Scenario: Reverse the reviewed crate conversion

- **WHEN** the current mounted pair matches the conversion of the exact original layer
- **THEN** restore the original layer bytes and remove the dedicated creator in one transaction

#### Scenario: A late change or a shared creator blocks the pair

- **WHEN** a mounted baseline or destination changes, another owner references the dedicated creator, or removal would reveal a packed copy of the creator
- **THEN** the relevant operation refuses before creating a backup or writing either document

### Requirement: Only reviewed set classes are editable
Set operations SHALL accept only classes whose layout and peers are reviewed; any other class SHALL be
refused and the document SHALL stay unchanged.

#### Scenario: Unreviewed physics peer
- **WHEN** a replace touches an entity whose sets include an unreviewed physics peer
- **THEN** the operation is refused and names that class

### Requirement: Unconfirmed enums have no default domain
An enum type without a confirmed definition SHALL preserve existing values byte-for-byte,
SHALL NOT offer named variants or accept a changed numeric value through a default domain,
and SHALL NOT inherit another enum's domain from a renamed or deprecated native field.

#### Scenario: Legacy NPC enum
- **WHEN** a test document declares `gEPlayerCrime` while the current NPC accessor declares `gECrime`
- **THEN** reading and unchanged writing preserve the old type and payload, and a numeric change
  without an explicitly supplied verified domain is refused

#### Scenario: Unknown eEPhysicRangeType number
- **WHEN** a caller sets an `eEPhysicRangeType` value that is not a confirmed variant
- **THEN** the value is refused

### Requirement: Bounds stay valid
A set operation SHALL keep the entity and ancestor bounds consistent and SHALL refuse to remove the
last bounds source unless a reviewed rule covers it.

#### Scenario: Removing the only mesh set
- **WHEN** a remove targets the only set that provides an entity's bounds outside a reviewed owner profile
- **THEN** the operation is refused

### Requirement: Geometry edits preserve unexplained layer extents

For a layer property-set edit that changes geometry, the root and the context bounds SHALL each
contain the resulting union of stored entity tree boxes. If either prior box differed from the
prior union, the corresponding result SHALL also contain that prior box. The report SHALL indicate
conservative retention when a retained extent changes the final union. A missing context box SHALL remain absent.

#### Scenario: Only the context has a separately stored extent
- **WHEN** a property-set edit shrinks the entity union and the old root matched the old union
- **THEN** the root shrinks to the new union, and the context retains its prior extent

#### Scenario: Only the root has a separately stored extent
- **WHEN** a property-set edit shrinks the entity union and the old context matched the old union
- **THEN** the context shrinks to the new union, and the root retains its prior extent

#### Scenario: Recalculated geometry encloses all retained extents
- **WHEN** the new unions already contain the affected stored extents
- **THEN** the final bounds match the new unions and the report shows no conservative retention

### Requirement: Geometry edits report covered stored extents

The report SHALL identify when a prior owner, ancestor, root or context box differed
from its computed union and the new union covers that stored extent completely.
Coverage of a root or context box SHALL require a complete prior entity union.

#### Scenario: Growth covers an unexplained stored extent
- **WHEN** a layer edit makes a previously differing stored box equal to its new union
- **THEN** the report marks the covered extent because a later read of the layer cannot recover the prior difference

### Requirement: Layer geometry edits keep corresponding spheres consistent

The stored world and tree spheres SHALL retain their original bytes when their corresponding boxes compare equal.
When a box changes, the sphere SHALL use the native dynamic setter's arithmetic.

#### Scenario: An edit changes the geometry source and keeps the same bounds
- **WHEN** the new world box or tree aggregate equals its prior box
- **THEN** the corresponding sphere retains its serialized values, including the original rounding

#### Scenario: An exact geometry edit shrinks the owner and its ancestors
- **WHEN** a property-set edit shrinks a box with known contributions
- **THEN** its sphere center uses half the sum of the endpoints and its radius uses half the length of the full diagonal

### Requirement: Independent mesh leaves can use the dynamic empty-bounds fallback

An offline layer edit SHALL support removing the sole mesh while retaining the illumination
set on an unnamed top-level leaf with a reviewed owner envelope, explicit zero save relevance
and no creator. The input owner, layer and context bounds SHALL be consistent.

#### Scenario: Remove the sole mesh from an independent layer leaf
- **WHEN** an offline edit removes the mesh from an eligible leaf
- **THEN** only the illumination set remains and the identity and pose stay unchanged
- **AND** the local box uses the owner's local translation with a one-centimetre half-extent
- **AND** the edit recalculates the world node and rebuilds the layer and context bounds from the stored tree boxes
- **AND** the saved layer can be restored

### Requirement: Final independent mesh leaf saves retain their layer and reference isolation

An edit that removes the sole mesh SHALL use a complete mounted project reference snapshot.
The edit SHALL keep the owner in the planned layer and without incoming references through
the final transaction.

#### Scenario: A composed layer edit adds an incoming reference
- **WHEN** a composed document adds a reference to the edited leaf
- **THEN** the transaction refuses before creating a backup or writing a document

### Requirement: Parent boundary preview follows the immediate native action

The diagnostic SHALL merge the explicit world node and the supplied child tree boxes in
sibling order. Equal endpoints SHALL retain the earlier bits. The preview SHALL report the
immediate parent or context action and preserve the serialized bounds and saved state.

#### Scenario: A previous child face coincides with the parent
- **WHEN** any endpoint of the previous tree box equals its corresponding parent endpoint
- **THEN** the preview requests a parent rebuild even if the new tree box fits inside the parent

#### Scenario: The parent already contains the new tree
- **WHEN** no previous tree endpoint equals the corresponding parent endpoint and the new tree box fits inside the parent
- **THEN** the preview retains the parent box

#### Scenario: The new tree extends outside the parent
- **WHEN** no previous tree endpoint equals the corresponding parent endpoint and the new tree box extends outside the parent
- **THEN** the preview reports the direct union of the parent and new tree boxes

#### Scenario: A dynamic entity has no parent
- **WHEN** the caller supplies an attached root context or a detached entity
- **THEN** the preview requests the computed context box only for the attached root

#### Scenario: A supplied box is unsupported
- **WHEN** an input box has nonfinite coordinates, inverted extents or a partial invalid sentinel
- **THEN** the preview refuses it and accepts the complete native empty sentinel

### Requirement: Attached dynamic node previews follow the native world-box update

The preview SHALL accept an explicit local box, world matrix, previous world node box and
tree-validity flag. It SHALL preserve the serialized node and tree state.

#### Scenario: The attached node has a finite transform
- **WHEN** the input matches the supported box and matrix profile
- **THEN** the preview reports the world box from the affine center and half-extents path or the projective corner path
- **AND** the projective path retains the earlier endpoint bits when two values compare equal

#### Scenario: The native gate retains the existing node state
- **WHEN** the candidate and previous world boxes compare numerically equal and the new local validity matches the tree-validity flag
- **THEN** the preview reports that the existing node box and sphere are retained

#### Scenario: The native gate requests a node write
- **WHEN** either comparison differs
- **THEN** the preview reports the replacement sphere from the new world box, including the native empty sphere for the complete empty box

#### Scenario: The supplied input or calculated geometry is unsupported
- **WHEN** a box or matrix is malformed, or the required transform or sphere produces a nonfinite result
- **THEN** the preview refuses the input

### Requirement: Dynamic matrix dependency previews expose the root and attached branches

The read-only preview SHALL accept explicit node snapshots and report the candidate world
matrix, the world notification decision, and the immediate boundary result.

#### Scenario: A root enters the matrix dependency callback
- **WHEN** the caller supplies an ordered list of child tree boxes after their recursive updates
- **THEN** the preview copies the local matrix and requests a world notification even if the previous world matrix compares equal
- **AND** the new tree box starts empty and merges the supplied child boxes in order

#### Scenario: An attached node changes its world matrix
- **WHEN** the native product of the local and parent matrices differs numerically from the previous world matrix
- **THEN** the preview requests a world notification and a node box and sphere write even when the candidate box compares equal

#### Scenario: An attached matrix compares equal
- **WHEN** the candidate matrix compares numerically equal to the existing world matrix
- **THEN** the preview retains the stored matrix and reports a node write only if the bounds or validity comparison differs

### Requirement: Prefetch boundary previews use explicit runtime snapshots

The read-only preview SHALL take the post-update world node sphere, enabled and validity flags,
range values and registration state. The result SHALL describe the immediate tree action.

#### Scenario: A node fails either admission gate
- **WHEN** the entity is disabled or its world node is invalid
- **THEN** the preview reports removal for an existing prefetch entry or retains the absent state

#### Scenario: An admitted node requests an explicit cache-in range
- **WHEN** the cache-in range is positive
- **THEN** the prefetch sphere retains the node center and uses that range as the radius
- **AND** the preview reports a warning if the view range exceeds the resulting radius

#### Scenario: An admitted node uses the view or admin range
- **WHEN** the cache-in range is zero or negative
- **THEN** the preview adds the positive view range or the supplied admin default to the node radius using single-precision arithmetic

#### Scenario: An admitted node retains a scene registration
- **WHEN** the prefetch registration also has a scene entry
- **THEN** the preview reports a separate refresh of the scene entry using the original world node sphere

#### Scenario: Required sphere or range values are nonfinite
- **WHEN** an admitted action requires a nonfinite value or the radius calculation overflows
- **THEN** the preview refuses that action and preserves the source snapshot

### Requirement: Bounds inspection follows native visual predicates
Bounds inspection SHALL use the reviewed native IsVisual callbacks, including the inverse
EditorBillboard flag. Application-dependent or malformed predicates SHALL remain unknown
unless another set proves a visual is present. A class-name shortlist SHALL NOT determine
whether conditional collider or collision-circle contributions are suppressed.

#### Scenario: A billboard is marked as editor-only
- **WHEN** EditorBillboard is true and no other set proves a visual is present
- **THEN** inspection includes the nonvisual collider contribution as approximate without the owner scale context

#### Scenario: A retained Interaction provides a native visual
- **WHEN** Interaction proves HasVisual true beside a nonoverriding collider and an Effect
- **THEN** the collider contribution is suppressed and the Effect origin remains in the bounds

#### Scenario: Inspect a static collision circle
- **WHEN** a reviewed nonvisual circle has paired finite Offset and Radius arrays
- **THEN** inspection merges its origin and planar circle boxes, regardless of EnabledAsObstacle
- **AND** inspection does not authorize navigation or geometric set edits

### Requirement: Incomplete bounds contributions cannot be masked
Inspection SHALL mark an unreviewed, malformed or owner-dependent contribution approximate
even when another contribution is valid. A primary L01 mesh header SHALL NOT prove the complete
native multi-LOD extent. Structural geometry planning SHALL refuse an approximate result
without modifying the source or producing a save plan.

#### Scenario: An L01 mesh is retained beside an Effect
- **WHEN** only the primary mesh header is available to the bounds calculation
- **THEN** its extent remains approximate despite the valid Effect origin, and structural planning refuses

#### Scenario: A collider lacks its native owner scale context
- **WHEN** a nonvisual collider's raw outer box is available but the native scale factor is unproven
- **THEN** inspection reports an approximate box and geometric planning refuses for layers and templates

### Requirement: Layer-context collider inspection follows the attached-owner callback
Read-only layer inspection MAY use the serialized owner's world matrix with a reviewed strict
collider schema. Nonvisual contributions SHALL merge all primary outer boxes, then multiply all
six coordinates by the first world-basis row's magnitude, using native f32 arithmetic and its
squared-length epsilon check. Visual contributions SHALL merge only overriding shapes without
that scaling. This inspection SHALL NOT change structural editing or infer a template context.

#### Scenario: A nonvisual owner has a nonunit first world axis
- **WHEN** its reviewed finite raw boxes and world basis yield a finite scaled contribution
- **THEN** layer inspection scales the collider union about the origin without scaling other sets
- **AND** other world axes and the local matrix do not select the collider factor

#### Scenario: Invalid context or malformed collider beside a valid constant box
- **WHEN** a required basis, shape frame or scaled contribution is invalid or overflows
- **THEN** inspection remains approximate or refuses, without rewriting any document bytes

### Requirement: Direct template attachment diagnostics remain separate from instance bounds
An explicit read-only direct-template diagnostic MAY model the reviewed collider/body attachment
branches. The template collider SHALL merge only canonical OverrideEntityAABB shapes without
HasVisual or an instance world scale. The ordinary template RigidBody SHALL bypass HasVisual but
retain collider-presence suppression. The diagnostic SHALL refuse referenced-template owners,
retain incomplete resource/runtime contributions and preserve generic planner context and policies.

#### Scenario: Inspect a nonvisual direct template with a nonoverriding collider
- **WHEN** an Effect and reviewed nonoverriding collider are attached directly to a template
- **THEN** the explicit diagnostic includes only the Effect origin, while context-free inspection retains its approximate raw collider diagnostic
- **AND** a constructed layer instance may have a different collider contribution

#### Scenario: Direct template body has a visual peer
- **WHEN** the ordinary reviewed body is attached directly to a template without a collider
- **THEN** it contributes the origin even when its peers prove a visual
- **AND** adding a collider suppresses that body contribution independently of visual state

#### Scenario: A template refers to another template or a consumed frame is malformed
- **WHEN** the direct-template diagnostic receives a referenced-template owner or malformed collider/body data
- **THEN** it refuses or remains incomplete without resolving inheritance or modifying any bytes
- **AND** diagnostic certainty never grants structural edit eligibility

### Requirement: Serialized template-chain inspection preserves dependency uncertainty
Read-only inspection SHALL require a unique source and follow its serialized creator/ref_template
chain in one immutable snapshot, retaining edge order, template namespace and raw PropertyId
metadata. Missing, ambiguous and cyclic targets SHALL retain the final attempted edge. Traversal
SHALL be iterative and bounded by visited identities. A direct terminal SHALL NOT prove native
load/patch success or enable structural/save operations.

#### Scenario: A creator refers through several template aliases
- **WHEN** all serialized targets are unique and the final template has no ref_template
- **THEN** inspection reports each edge in order, exact metadata and the direct terminal from the same snapshot
- **AND** it makes no claim about native class transfer, late overlays or constructed bounds

#### Scenario: A world entity shares a template target GUID
- **WHEN** a chain edge uses a GUID also present in the world namespace
- **THEN** only template candidates determine that edge's resolution; world nodes cannot satisfy or disambiguate it

#### Scenario: A target is missing, duplicated or cyclic
- **WHEN** following a serialized edge cannot continue uniquely without revisiting an identity
- **THEN** inspection reports the missing target, all ambiguous candidates or cycle identity and retains the final attempted edge
- **AND** it neither selects a first match nor repairs any input

#### Scenario: Source documents change after indexing
- **WHEN** callers modify their parsed documents or build a separate changed snapshot
- **THEN** inspecting the original snapshot retains its original chain outcome and bytes

### Requirement: Live AABB previews expose explicit setter arguments
Read-only primitive previews SHALL report native AABB setter arguments using reviewed f32
arithmetic on an explicit finite local box and matching primitive kind. Capsule height SHALL
remain unknown without an explicit stable live radius readback. Invalid or overflowing inputs
SHALL refuse. Previews SHALL NOT infer native shape existence, setter success, resource state,
AdaptScale or changes to stored geometry and structural/save policies.

#### Scenario: Preview sphere or box arguments
- **WHEN** callers supply a finite valid local AABB and box or sphere kind
- **THEN** preview preserves native center addition, cm-to-metre conversion, quarter multiplication and sphere GetMaxExtend half/minimum arithmetic
- **AND** it does not replace those arguments with a conventional fitted primitive

#### Scenario: Capsule radius getter is unavailable
- **WHEN** callers supply capsule kind and a local AABB without live radius readback
- **THEN** preview reports the requested radius and an unknown height
- **AND** an explicit finite stable readback permits native height arithmetic with its minimum clamp

#### Scenario: Native arithmetic overflows
- **WHEN** finite source endpoints overflow native center or extent arithmetic, or an explicit readback overflows consumed radius arithmetic
- **THEN** preview refuses instead of masking the overflow through a clamp or rearranged formula

#### Scenario: A stored collider has no runtime adaptation fields
- **WHEN** a hypothetical preview succeeds using an explicitly supplied stored box
- **THEN** absent runtime AdaptToAABB/AdaptScale fields remain absent and existing layer/template structural refusals stay unchanged

### Requirement: Collision resource headers retain independent boundary observations
Read-only CM00 inline and catalogue inspection SHALL validate complete reviewed envelopes,
ordered IsConvex/Boundary/SubBoundaries fields and array framing. It SHALL preserve raw box
bits and distinguish aggregate, indexed and cooked boundaries. Missing indexed entries SHALL
remain absent without fallback. Header acceptance or equality SHALL NOT prove native loading,
cooking, complete contributions or structural/save eligibility.

#### Scenario: A valid aggregate has no indexed boundary
- **WHEN** the reviewed SubBoundaries array lacks the requested index
- **THEN** inspection reports absence, matching native caller-output retention, without substituting aggregate or cooked geometry

#### Scenario: An indexed boundary is invalid or nonfinite
- **WHEN** the serialized box contains native invalid sentinels or nonfinite float bits
- **THEN** read-only inspection retains their exact bits separately from geometric validity and cooked bounds without repair

#### Scenario: A later header field or catalogue key is malformed
- **WHEN** a complete-frame check finds wrong schema, size, version, array framing or ambiguous folded keys
- **THEN** strict inspection refuses even if an earlier Boundary was readable

#### Scenario: Inline and catalogue collision headers agree
- **WHEN** the same raw headers occur in a resource and its catalogue entry
- **THEN** inspection reports that agreement separately from decoded cooked meshes and native CacheIn/factory/cooking outcomes
- **AND** no resource generation or game write occurs during inspection

### Requirement: Short authored boundary callbacks retain native inputs
Read-only inspection SHALL copy a finite valid AreaBox and derive point/static light boxes
from canonical Range/Offset fields. Missing, duplicate, malformed or overflowing inputs SHALL
remain incomplete. Directional and hemisphere extents SHALL use the reviewed initial g_fHuge;
sky and precipitation extents SHALL use their separate native literal. Inspection SHALL NOT
authorize new structural classes or normalize stored owner boxes.

#### Scenario: Inspect a static light with a local offset
- **WHEN** its finite Range and Offset have unique reviewed types and encodings
- **THEN** the contribution is Offset minus/plus Range, without substituting WorldOffset or other fields

#### Scenario: A malformed light is retained beside a valid Effect
- **WHEN** a consumed field is absent, duplicated, wrongly typed or produces an invalid box
- **THEN** the aggregate remains approximate even though Effect contributes a valid origin

### Requirement: Attached RigidBody inspection follows native suppression
For a reviewed RigidBody on an attached layer owner, a proven visual or collider presence
SHALL suppress its contribution. Otherwise a proven nonvisual owner SHALL contribute the
origin. Unknown predicates without a collider SHALL remain incomplete. Template attachment
SHALL NOT be inferred from layer rules; structural policies SHALL remain separate.

#### Scenario: A visual physical item has both body and collider
- **WHEN** its authored sets prove HasVisual or contain a collider
- **THEN** the attached RigidBody contributes no additional bounds

#### Scenario: A nonvisual body has no collider
- **WHEN** the attached layer owner has a reviewed body schema and proven nonvisual peers
- **THEN** the body contributes only the origin without authorizing zero-point-only structural edits

### Requirement: Visual boundary arithmetic preserves native f32 overflow behavior
Billboard radius SHALL use separate f32 squares, addition, sqrt and half scaling. Decal and
billboard extents SHALL be finite and valid before union. Overflow SHALL NOT be masked by
another set's valid contribution; changed structural geometry SHALL refuse without mutation.

#### Scenario: Billboard size overflows native squared magnitude
- **WHEN** finite input dimensions overflow their native f32 squares
- **THEN** inspection remains incomplete and changed structural planning refuses, even if hypot would return a finite radius

#### Scenario: A supported visual change is serialized
- **WHEN** a finite billboard replacement is planned for a layer or template
- **THEN** the reported and reparsed contributions retain the native f32 radius and unchanged unrelated inputs

### Requirement: Weather inspection follows reviewed shape geometry
Read-only weather bounds SHALL require raw payload1, canonical Shape container version201
and unique finite consumed outer dimensions. Shape0/2 SHALL use OuterRadius and Shape1/3
OuterExtends. Shape0/1 SHALL replace the Y interval with initial signed g_fHuge. Unknown
shapes, unreviewed consumed encodings and invalid final extents SHALL remain incomplete.
Unused inner dimensions and unrelated properties SHALL stay byte-identical without default insertion.

#### Scenario: Inspect a two-dimensional weather rectangle
- **WHEN** Shape1 has reviewed OuterExtends
- **THEN** X/Z use the outer dimensions and Y uses signed g_fHuge, independently of the finite outer Y value

#### Scenario: Inspect a zero-sized three-dimensional zone
- **WHEN** the native subtraction/addition produces positive zero endpoints
- **THEN** inspection retains those exact float bits instead of substituting unary-negation signs

#### Scenario: Weather Shape has another container header
- **WHEN** its preserved header differs from the reviewed native-writer version201
- **THEN** this inspection profile remains incomplete without claiming that the native reader rejects the header

### Requirement: Baked spatial boxes remain explicitly approximate
Occluder v3 and PortalRoom v3/v4 stored boxes MAY be inspected only after full reviewed
array/BSP/cell framing checks. Their contributions SHALL remain approximate because owner
matrix updates can rebuild them from mesh resources. Prefix-only parsing, ignored historical
boxes and matching stored owner bounds SHALL NOT establish exact loaded geometry or enable edits.

#### Scenario: A portal room's raw box matches its owner
- **WHEN** the complete serialized cache frame is reviewed and its finite box is available
- **THEN** inspection may report that diagnostic box but the aggregate remains approximate

#### Scenario: Occluder v2 or a truncated nested structure
- **WHEN** the native reader ignores that historical prefix box or the complete frame cannot be parsed
- **THEN** inspection refuses the cached contribution without altering the original arrays, proxies or opaque numbers

#### Scenario: A decoded portal mesh is available for a room tree preview
- **WHEN** the mesh and explicit owner transform produce finite polygons within the reviewed limits
- **THEN** the read-only preview reports the recursive splitter and polygon order and each node's sphere
- **AND** the stored tree is preserved and its differences remain diagnostic observations

#### Scenario: A complete spatial frame contains stored portal links
- **WHEN** the room or occluder frame and all its link records match the reviewed wire layout
- **THEN** inspection reports ordered points, normals, proxy metadata and any stored box and area
- **AND** point-derived values and mounted target candidates remain separate observations

#### Scenario: A mounted portal marker lacks its original importer placement
- **WHEN** the compiled marker geometry survives without the source scene transform
- **THEN** an explicit test transform may supply a diagnostic frustum
- **AND** the stored link stays authoritative for the archived geometry and target

#### Scenario: Preview a portal marker at an explicit scene transform
- **WHEN** the compiled marker supplies valid position and normal streams and the caller supplies the scene transform
- **THEN** the read-only preview reports the selected normal indices, frame, local box, world planes and corners in importer order
- **AND** callers can use the world planes to preview room openings

#### Scenario: A portal marker has no usable volume
- **WHEN** the importer cannot select a second normal
- **THEN** the preview reports that the importer skips the marker
- **AND** malformed streams or undefined geometry produce a refusal

#### Scenario: An explicit frustum intersects a room tree
- **WHEN** the caller provides a valid frustum and room tree within the reviewed limits
- **THEN** the read-only preview reports ordered clipped fragments and the opening corners if a face qualifies
- **AND** the stored links remain separate from the geometric preview

#### Scenario: A frustum selects an attached occluder
- **WHEN** the caller supplies a valid owner world node box and the ordered occluder triangles
- **THEN** the read-only selection applies the native box gate and reports the first triangle accepted by all six face tests
- **AND** contact is included and selection may retain triangles separated by another axis

#### Scenario: An occluder is disabled or has no usable owner box
- **WHEN** the cell is disabled or its owner box is absent or has the native invalid sentinel
- **THEN** selection returns no hit before reading any triangle

#### Scenario: A target room supplies an occluder's reciprocal opening
- **WHEN** the supplied target has a reviewed room tree with a qualifying opening
- **THEN** the read-only preview reverses the room corners and negates its normal
- **AND** it calculates the area in the original room corner order

#### Scenario: The occluder has no qualifying target room opening
- **WHEN** the target is outdoor, another occluder, a room without a tree, or its tree yields no qualifying opening
- **THEN** the preview produces no reciprocal opening

#### Scenario: Replay an explicit portal cell registration history
- **WHEN** the caller supplies cell construction and removal events in order
- **THEN** the read-only replay appends each registration and removes the last matching entry while keeping the other entries ordered
- **AND** the mounted archive order remains an explicit test input

#### Scenario: Dispatch a marker against the replayed registrations
- **WHEN** the caller supplies one intersection result for each registered entry
- **THEN** the preview requests one outdoor call for one hit or two reciprocal calls in registration order for two hits
- **AND** zero hits produce no request and more than two hits report the ordered diagnostic list
- **AND** the cell opening builders determine which requests produce portal records

#### Scenario: Preview mixed cell dispatch from a marker pose
- **WHEN** the caller supplies a marker mesh, a scene transform and ordered cell registrations with explicit geometry and owner state
- **THEN** selection uses clipped fragments for rooms and the owner and triangle tests for occluders, even when an accepted cell yields no opening
- **AND** each ordered request reports optional geometry and area, using the source room tree for a room and the target room tree for an occluder
- **AND** a missing registered input refuses the preview, and a marker without a usable second normal skips selection
- **AND** the preview preserves the stored cell and link data

#### Scenario: An occluder mesh and owner transform are available
- **WHEN** the mesh's submesh index ranges and the explicit owner transform match the reviewed profile
- **THEN** the read-only preview reports the ordered input triangles, merged world positions, world normals and local areas
- **AND** the preview and stored occluder geometry remain separate observations

#### Scenario: An occluder submesh has paired directed edges
- **WHEN** each directed side has a reversed side in the same submesh
- **THEN** the read-only preview reports edges in first encounter order, pairs each side with the first available reverse, and reports each triangle's three edge indices in side order

#### Scenario: An occluder side lacks a reversed side in its submesh
- **WHEN** an edge remains unpaired after all triangles have been visited
- **THEN** the edge preview refuses and identifies the first unpaired edge without returning a partial edge list

#### Scenario: Closed occluder geometry has disconnected groups
- **WHEN** each connected group passes the native sidedness check
- **THEN** the read-only preview reports each group in first-triangle order with the corresponding source triangles
- **AND** the sidedness check starts anew for each group

#### Scenario: A connected occluder group crosses the sidedness tolerance
- **WHEN** distances across the group's plane and point pairs include one value below −0.01 and another above 0.01
- **THEN** the preview refuses the mesh without returning partial groups

#### Scenario: Convex occluder groups are ready for ordered shape construction
- **WHEN** the explicit mesh and transform pass edge closure and sidedness checks
- **THEN** the read-only preview returns triangles sorted by descending shape ID with native equal-ID order
- **AND** each shape reports its ordered sphere merge and contiguous triangle and edge ranges
- **AND** rebuilt edges refer to the sorted triangles and preserve the second pass order

### Requirement: Spatial resource diagnostics preserve separate dependency observations
Inspection SHALL require complete reviewed Occluder3/Room3/4 frames, canonical envelopes,
ordered typed fields and matching outer/raw versions, preserving historical fields.
Stored, inline and catalogue boxes SHALL stay separate and approximate. Mesh headers SHALL
have a complete property list and one finite bCBox Boundary. Header acceptance SHALL NOT
prove generated topology, native resource state or valid mesh payloads.

#### Scenario: A valid mesh Boundary precedes a malformed property
- **WHEN** the remaining property list is truncated or declares a second Boundary
- **THEN** mesh header diagnostics refuse without accepting the earlier Boundary or modifying any bytes

#### Scenario: A room has a valid stored box but no mounted mesh dependency
- **WHEN** the strict room frame parses and its compiled mesh file or catalogue entry is missing
- **THEN** diagnostics retain the stored box and report missing dependencies without repair
- **AND** the contribution stays approximate without inferring native load failure or granting structural edits

#### Scenario: A mesh or catalogue header differs from a stored spatial box
- **WHEN** dependency observations disagree after complete reviewed framing checks
- **THEN** diagnostics retain each observation without substituting the header as the rebuilt callback result

### Requirement: Portal room mesh input can be previewed in world coordinates
Read-only inspection SHALL accept an explicit decoded triangle mesh and owner world matrix.
It SHALL keep position and triangle order and use the native triangle winding and single-precision
arithmetic for the world positions and plane coefficients. Inspection SHALL refuse invalid
indices, nonfinite inputs or arithmetic, and undefined planes. The preview SHALL leave stored
boundary observations, generated BSP and portal cells, and edit eligibility unchanged.

#### Scenario: Inspect a translated room with opposite triangle windings
- **WHEN** a valid mesh contains two triangles with opposite windings and the owner has a translated matrix
- **THEN** the preview reports world positions in source order and opposite plane orientations with the native rounding

#### Scenario: A room mesh has an undefined plane
- **WHEN** malformed indices, nonfinite arithmetic or degenerate geometry prevent a valid plane
- **THEN** the full preview refuses and preserves the authored resource and room bytes

### Requirement: Portal room root split preserves reviewed polygon order and side tests
The root preview SHALL accept a matched list of mesh triangles, world positions and planes.
It SHALL reproduce the reviewed side tolerance, clipping, splitter ranking and child
fragment order. It SHALL report a leaf when no plane qualifies. Invalid indices, invalid
planes and nonfinite arithmetic SHALL refuse. The preview SHALL preserve the stored room
and resources and leave recursive construction and structural edit policy unchanged.

#### Scenario: A triangle crosses the selected plane
- **WHEN** the triangle has vertices outside both sides of the tolerance band
- **THEN** the preview places the computed intersection in both child fragments in native append order
- **AND** points inside the tolerance band are retained by both fragments

#### Scenario: No candidate has a fragment on the negative side
- **WHEN** all candidate partitions lack a negative-side polygon
- **THEN** the preview reports a leaf

### Requirement: Authored navigation bounds follow reviewed callbacks
After strict historical schema inspection, NavOffset bounds SHALL merge the origin and motion
positions; NavZone/NegZone SHALL merge the origin and Point values. NavPath/PrefPath SHALL merge
the origin and full three-dimensional center/radius boxes from paired Point and Radius/PointRadius
arrays. Empty arrays SHALL retain the native origin; equal endpoints SHALL retain previous float bits.
This callback model SHALL NOT authorize navigation operations or establish graph/load equivalence.

#### Scenario: A NavOffset has orientation and direction metadata
- **WHEN** its reviewed motion positions are available
- **THEN** the boundary uses positions and origin without expanding by rotation, OffsetCircle or direction metadata

#### Scenario: A NavPath has UnlimitedHeight enabled
- **WHEN** its reviewed point/radius arrays form finite valid boxes
- **THEN** the boundary still expands all three axes by radius without substituting a huge Y interval

#### Scenario: A paired path array is incomplete or overflows
- **WHEN** point/radius counts differ, a radius is negative or the computed box is invalid
- **THEN** inspection remains incomplete even beside a valid Effect, without repairing arrays or changing bytes

#### Scenario: A visual edit retains a navigation peer
- **WHEN** a changed Mesh plan retains one of the five newly inspected navigation classes
- **THEN** the existing structural refusal remains in force despite the available authored boundary

### Requirement: Anchor seed diagnostics remain incomplete
After strict reviewed v2 schema inspection, Anchor diagnostics SHALL include the native origin
plus/minus300 seed and SHALL remain approximate. Runtime Interaction membership and world
positions SHALL NOT be inferred from authored fields, matching stored boxes or absent links.
Application-dependent IsVisual SHALL remain unknown unless another set proves a visual.
Malformed Anchor data SHALL NOT supply a seed or become masked by another valid contribution.

#### Scenario: An authored Anchor has zero MaxUsers
- **WHEN** the v2 frame has no serialized Interaction list and MaxUsers is zero
- **THEN** layer and template inspection include only the known seed, retain incompleteness and preserve all bytes

#### Scenario: A visual mesh is retained beside Anchor
- **WHEN** its valid resource box is merged with Anchor diagnostics
- **THEN** the known seed expands the union as needed but the result remains approximate and existing structural refusals remain in force

### Requirement: Anchor callback preview uses explicit world positions
A separate read-only Anchor preview SHALL require the reviewed v2 frame and an explicit list
of linked Interaction world positions from a single runtime state. The preview SHALL merge
the positions directly into the origin seed. It SHALL reject nonfinite positions.
Authored inspection and structural edit eligibility SHALL retain their existing rules.

#### Scenario: Linked Interactions extend the seed
- **WHEN** the caller supplies linked Interaction world positions outside the seed
- **THEN** the preview extends the corresponding endpoints with those world coordinates
- **AND** the preview does not apply the Anchor owner's inverse transform

#### Scenario: A supplied Interaction position is nonfinite
- **WHEN** any supplied position contains a nonfinite component
- **THEN** the preview refuses without returning a partial box

### Requirement: SpeedTree header diagnostics retain loaded-state incompleteness
Read-only SpeedTree diagnostics SHALL require the reviewed authored frame and canonical consumed
encodings before resolving its compiled resource. ST01 header and cache inspection SHALL reject
unreviewed framing, invalid boxes and duplicate cache keys. A valid file Boundary MAY contribute
to diagnostics but SHALL remain approximate without proof of native cached/loaded state.
Stored owner boxes and unrelated bytes SHALL remain unchanged.

#### Scenario: A tree has a valid inline resource box
- **WHEN** the reviewed ST01 header provides a finite Boundary and opaque SPT data has exact framing
- **THEN** diagnostics merge that resource box and report loaded-state incompleteness for layers and templates

#### Scenario: A tree file matches its mounted catalogue
- **WHEN** the read-only census finds equal Boundary bits in both sources
- **THEN** it reports correspondence without enabling structural edits or replacing stored owner boxes

#### Scenario: The bound tree resource survives a path change or cache-out
- **WHEN** the caller supplies the retained resource snapshot after the event
- **THEN** the explicit preview uses the retained box when the state is nonzero
- **AND** a missing resource, state zero or the native empty-box sentinel contributes no finite extent
- **AND** other malformed selected boxes cause the preview to refuse

#### Scenario: A tree billboard mesh lookup fails to produce an available replacement
- **WHEN** the explicit setter outcome is a failed lookup, a failed mesh dispatch or a state-zero mesh
- **THEN** the preview applies the boundary callback to the previous resource snapshot

#### Scenario: A tree billboard mesh lookup succeeds
- **WHEN** the explicit setter outcome is a resolved mesh with nonzero state
- **THEN** the preview applies the boundary callback to the replacement snapshot

### Requirement: Particle boundary previews use explicit noninstanced buffers
A read-only Particle boundary preview SHALL consume an ordered noninstanced snapshot.
It SHALL apply the native record gates and merge both extent endpoints for each
accepted record. A world-coordinate snapshot SHALL supply the inverse owner matrix.
Nonfinite or overflowing boundary inputs SHALL refuse. The authored bounds policy
SHALL retain its partial result.

#### Scenario: A supported particle record passes the gates
- **WHEN** the time comparison, clear flag bit, scalar fields and both squared lengths pass
- **THEN** the preview merges the two extent endpoints and counts the accepted record
- **AND** the preview transforms the union by the supplied inverse owner matrix for world coordinates

#### Scenario: The snapshot has no accepted particle record
- **WHEN** the buffer is empty or all finite records fail the gates
- **THEN** the preview returns the all-positive-zero local origin box

### Requirement: Particle curves distinguish arrays from discarded legacy blobs
Particle curve inspection SHALL read version 1 byte counts and key arrays consistently with their
reviewed stride. Other curve versions SHALL consume their declared opaque byte block, preserving
all bytes. Inconsistent counts and truncation SHALL refuse copying; the existing exact stock
short-tail reference exception SHALL NOT become general copying permission. Particle authored
properties or empty fresh state SHALL NOT establish a complete runtime boundary.

#### Scenario: A particle curve contains an old byte block
- **WHEN** its curve version differs from 1 and the declared bytes are present
- **THEN** unchanged string walking and document readback preserve that block without treating its first bytes as an element count

#### Scenario: An old particle tail declares more bytes than remain
- **WHEN** the known stock v2 record declares 45 bytes but retains 38
- **THEN** the exact reference-only exception remains separate and copying still refuses

### Requirement: Authored actor and billboard resources remain partial diagnostics
Animation and tree billboard-mesh diagnostics SHALL require their reviewed ordered fields,
canonical base frames and complete raw payloads before resource lookup. MA02 file and cache
inspection SHALL check complete header framing and unique finite Boundary values, preserving
opaque bytes. Resource diagnostics SHALL remain approximate despite a valid header; cache/file
differences and missing inline resources SHALL NOT be silently repaired or treated as loaded state.

#### Scenario: Animation has a historical field list
- **WHEN** its reviewed frame omits RagDollMass but retains the required fields
- **THEN** read-only resource inspection preserves that omission and original bytes while retaining runtime incompleteness

#### Scenario: A billboard mesh has raw records and vectors
- **WHEN** both reviewed arrays and the final base frame are complete
- **THEN** diagnostics use its mesh resource header without interpreting raw arrays as geometric bounds or enabling structural operations

#### Scenario: Actor file and catalogue boxes differ
- **WHEN** read-only inspection observes different Boundary bits
- **THEN** it preserves both observations and does not normalize stored owner boxes or infer the native loaded result

### Requirement: BodyPart helper dispatch is separate from standalone contribution
Read-only inspection SHALL retain BodyPart's inherited invalid-box virtual callback. Its
nonvirtual runtime helper SHALL NOT become an independent resource contribution. Explicit
expanded-pose arithmetic SHALL use separate f32 span subtraction, 0.1 scaling and endpoint
subtraction/addition, refusing invalid or overflowing results without inferring a runtime branch.

#### Scenario: A mesh owner also carries BodyPart
- **WHEN** the native virtual callback is evaluated for authored set contributions
- **THEN** BodyPart does not add its actor resource box or mark the mesh incomplete merely because its runtime helper exists

#### Scenario: Pose span overflows despite finite endpoints
- **WHEN** explicit pose expansion overflows the native f32 span or result
- **THEN** the arithmetic helper refuses instead of substituting a rescaled formula or masking the result with another contribution

### Requirement: Animation callback previews use explicit actor snapshots
The read-only Animation preview SHALL use the supplied actor pose, fallback, runtime flags,
static-pose count and ordered BodyParts after any resource refresh. Each BodyPart snapshot
SHALL supply its own pose and fallback. The preview SHALL refuse malformed contributing
boxes and preserve the native empty fallback. Authored inspection SHALL still report
runtime incompleteness when it has only resource headers.

#### Scenario: An Animation pose is absent or unusable
- **WHEN** the actor has no pose, its pose is a point or an endpoint has the native empty sentinel for that side
- **THEN** the preview returns the Animation fallback and skips the BodyParts

#### Scenario: A valid pose selects expansion
- **WHEN** runtime flag 4 is set or the static-pose count is nonzero
- **THEN** the preview expands the pose without merging the Animation fallback or BodyParts

#### Scenario: A valid pose selects the ordinary merge
- **WHEN** neither expansion flag is set
- **THEN** the preview begins with the Animation pose and merges its fallback
- **AND** it merges each usable BodyPart pose and that part's fallback in attachment order, retaining the earlier bits for equal endpoints

### Requirement: Specialized cached boundaries require complete preserved frames
Read-only LightStreaks and Vegetation diagnostics SHALL validate the reviewed root fields
and complete nested payload before exposing a finite stored box or a Vegetation version 1
node union. Their results SHALL remain approximate because mesh rebuilding or grid
aggregate refresh can change the native contribution. Inspection SHALL preserve unused records
and original owner bounds byte for byte.

#### Scenario: A Vegetation grid uses its older format
- **WHEN** grid version 1 contains node data without a stored aggregate
- **THEN** the preview merges occupied slots in ascending slot order before reinsertion and uses the last record for each slot
- **AND** inspection labels a finite union as a reconstructed contribution and leaves the stored-cache result absent

#### Scenario: A Vegetation version 1 grid is empty
- **WHEN** the reviewed grid is empty or its final node boxes all contain the native empty-box sentinel
- **THEN** the grid preview returns the native invalid box and contributes no finite extent

#### Scenario: A Vegetation version 1 grid contains malformed node data
- **WHEN** a slot falls outside the reviewed grid or a contributing node box is malformed
- **THEN** the preview refuses the union and leaves the generic contribution incomplete

#### Scenario: Vegetation applies the authored grid node dimension during load
- **WHEN** a reviewed grid loads successfully and both its serialized and authored dimensions are finite and positive
- **THEN** the load preview reports whether the dimensions differ and retains the reader's aggregate for either dimension outcome
- **AND** it uses the loaded node union for version 1 and the stored aggregate for version 2

#### Scenario: Vegetation explicitly refreshes the grid aggregate
- **WHEN** the caller supplies the current node boxes in slot order
- **THEN** the refresh preview merges those boxes and uses a cube from minus one to plus one centimeter on each axis if the union is empty
- **AND** it reports the refreshed aggregate separately from the load-time aggregate

#### Scenario: LightStreaks cache differs from mesh widening
- **WHEN** its stored box differs from the explicit mesh Boundary widened by MaxLenght
- **THEN** both observations remain separate and no cache or owner bounds are repaired
- **AND** a polygon diagnostic reports the union of finite serialized vertices independently of both observations

#### Scenario: A LightStreaks property notification does not select mesh rebuilding
- **WHEN** the notification selects a material lookup or render buffer disposal
- **THEN** the property preview retains the cached box

#### Scenario: A LightStreaks Mesh notification selects rebuilding
- **WHEN** the exact `Mesh` notification arrives with a false flag and a successful resource rebuild is supplied
- **THEN** the property preview widens the supplied resource box by the assigned MaxLenght

#### Scenario: A resolved LightStreaks mesh has cache state zero
- **WHEN** the resolved resource remains in state zero after the cache request
- **THEN** the preview reports polygon disposal and retains the cached box

#### Scenario: A LightStreaks mesh rebuild outcome is unresolved
- **WHEN** a `Mesh` notification selects rebuilding and the resolved resource outcome is absent
- **THEN** the preview refuses the transition

#### Scenario: Native template transfer clones LightStreaks with a successful mesh rebuild
- **WHEN** the full descriptor copy sends the `Mesh` notification on a fresh destination and the mesh resource rebuild succeeds
- **THEN** the native callback widens the resource box by the initialized 200 cm before the donor length arrives
- **AND** the subsequent `MaxLenght` notification preserves that cache for the attached owner's refresh
- **AND** read-only inspection keeps the serialized template cache as a separate observation

### Requirement: Non-corpus editor callbacks retain unresolved dependencies
Static review of Editor, DummyVisual and VegetationBrush callbacks SHALL NOT authorize
complete authored contribution models without reviewed schemas, owner layout and caller
output initialization. Editor's conditional native +/-100 cm fallback SHALL remain distinct
from the inspector's unresolved +/-50 cm diagnostic cube. Brush mode-selected Size or
RubberRadius SHALL NOT establish a default numeric domain or substitute for full framing.

#### Scenario: An unreviewed editor peer is retained beside a valid Effect
- **WHEN** inspection encounters synthetic or unreviewed editor fields with another valid contribution
- **THEN** the aggregate stays approximate, retaining unrelated bytes and the valid contribution
- **AND** structural layer/template edits with that retained peer continue to refuse

#### Scenario: The mounted corpus contains no editor-class instances
- **WHEN** an exact document census finds no instances of the reviewed non-corpus callback families
- **THEN** absence grants no schema acceptance, native runtime result or complete contribution

### Requirement: Mover diagnostics preserve host-mode dependence
Read-only Mover framing and animation enumeration SHALL NOT imply the application's editor mode
or add editor-only key bounds as an exact authored contribution. The reviewed stock GameApp
false editor result SHALL remain distinct from unknown generic host state. Structural policies
SHALL remain unchanged by this diagnostic inspection.

#### Scenario: A valid Mover retains an Effect origin
- **WHEN** general authored bounds inspection lacks a proven host mode
- **THEN** the Effect contribution remains but the Mover keeps the aggregate incomplete even when its animation array is empty

### Requirement: Checked mesh LOD boundaries follow native naming and order
A checked L01 contribution SHALL use native last-extension splitting, the case-sensitive L01
suffix and at most four sequential compiled meshes. Each used level SHALL have a unique mounted
file and cache entry with finite, valid, bit-identical boundaries. The first level absent from
both sources SHALL stop enumeration; a missing primary, one-sided absence, ambiguity or
disagreement SHALL refuse the checked contribution. These checks SHALL NOT widen owner edit policy.

#### Scenario: A later LOD extends the primary mesh
- **WHEN** all used cache and inline boundaries agree and L02 extends L01
- **THEN** the checked contribution includes both boxes and retains both resource dependencies

#### Scenario: The first absent level precedes another file
- **WHEN** L01 is checked, L02 is absent from cache and mounted files, and L03 exists
- **THEN** the contribution includes only L01 and records the L02 stopping absence

#### Scenario: Naming differs from the native L01 suffix
- **WHEN** a filename has lowercase l01 or its final extension consumes a dotted L01 suffix
- **THEN** it follows native single-resource naming rather than LOD enumeration

### Requirement: Mesh geometry planning requires a valid static mesh header
A geometry plan based on a mounted inline mesh SHALL require a complete MS02
property list with exactly one valid bCBox Boundary in the static mesh class.
The embedded object and nonempty mesh payload SHALL occupy complete,
nonoverlapping file ranges. The object's declared body size SHALL match its frame.

#### Scenario: The inline mesh has a valid first Boundary in an invalid header
- **WHEN** the property list is truncated after Boundary or contains a second Boundary
- **THEN** both layer and template geometry planning refuse even if the cached box matches

#### Scenario: The inline mesh has a valid Boundary and invalid file ranges
- **WHEN** a mesh declares an incomplete object or payload, or its payload overlaps the object
- **THEN** ordinary and L01 geometry plans refuse even if the cached box matches

### Requirement: Geometry saves retain the mounted inline mesh source
A layer or template geometry save that uses a mounted inline mesh boundary SHALL
recheck the unique virtual resource, its full bytes and its compiled cache
boundary. A present cache boundary SHALL match the inline header bit for bit.
An absent cache record permits the inline boundary. Both staged and installed
saves SHALL check that the cache record retains its planned presence and
boundary before any backup or file write.

#### Scenario: An inline mesh changes after planning
- **WHEN** the mesh differs, disappears or no longer resolves to the same unique resource
- **THEN** the save refuses before creating a backup or writing any document

#### Scenario: The inline and cached boxes disagree during planning
- **WHEN** a mounted cache record for the selected mesh contains different boundary bits
- **THEN** the editor refuses the geometry plan

#### Scenario: The relevant cache record changes after planning
- **WHEN** the selected mesh's cache record is added, removed or has different boundary bits
- **THEN** the save refuses before creating a backup or writing any document

#### Scenario: An unrelated mesh or cache record changes after planning
- **WHEN** an unrelated mesh or cache record changes and the captured dependencies remain valid
- **THEN** the save can proceed and its document backup can restore the previous state

### Requirement: Mesh resource snapshots expose selection and local bounds

Read-only previews SHALL take explicit resource slots, cache availability and state. The
prefetch preview SHALL also take the owner sphere center, query position and level ranges.

#### Scenario: A query meets a level threshold exactly
- **WHEN** the squared distance equals the squared threshold during the backward scan
- **THEN** the preview continues toward the nearer slot using single-precision arithmetic

#### Scenario: Prefetch selects an empty slot or a resource without a cache
- **WHEN** a nearer level was selected but its pointer or cache is absent
- **THEN** the preview reports the selected slot and missing dependency without choosing another resource

#### Scenario: A cached header has nonzero state
- **WHEN** a present slot holds a nonzero resource state, including header state 1
- **THEN** its box contributes to the local boundary regardless of level selection
- **AND** the boundary merges all contributing slots in ascending order and retains earlier equal endpoint bits

#### Scenario: Every slot is absent or has state zero
- **WHEN** no slot contributes a box
- **THEN** the preview returns the native empty box

#### Scenario: A required input is malformed
- **WHEN** a contributing resource supplies an invalid box other than the complete empty sentinel, or an admitted prefetch requires a nonfinite position or range or more than four levels
- **THEN** the affected preview refuses the input and preserves the resource snapshot

### Requirement: Mesh cache previews expose immediate slot transitions

The read-only cache preview SHALL take an attached MS02 mesh slot and an explicit event
and outcome. It SHALL retain the header box and report the resulting resource state and
the immediate prefetch action. Unsupported event and slot combinations SHALL be refused.

#### Scenario: An asynchronous request is admitted
- **WHEN** a header-only resource is opened for asynchronous loading
- **THEN** the preview reports pending state and a deferred prefetch
- **AND** its header box still contributes to the local boundary

#### Scenario: The load reaches a cache limit
- **WHEN** the hard limit blocks an asynchronous open or the soft limit blocks a supplied data load
- **THEN** the preview retains the resource state
- **AND** a prefetch for that header-only or pending slot is deferred

#### Scenario: A data load succeeds
- **WHEN** a direct prefetch loads the data or a later prefetch replays against a loaded slot
- **THEN** the preview reports loaded state and dispatch
- **AND** processing a queued load itself reports the state change before the separate prefetch replay

#### Scenario: A selected resource fails
- **WHEN** an open or data load fails
- **THEN** the preview reports state zero and the slot stops contributing to the local boundary

#### Scenario: The cache evicts a loaded resource
- **WHEN** the cache evicts a loaded resource
- **THEN** the preview reports header-only state and the header still contributes

### Requirement: Mesh assignment and dynamic local refresh support explicit snapshots

The read-only assignment preview SHALL report the four resulting resource slots and the
stored level count from the filename and supplied cast results. The dynamic local boundary
preview SHALL use the supplied effective results of `GetBoundary(false)` in native array
order and the owner's local translation. These previews SHALL preserve serialized extents.

#### Scenario: A level lookup fails during L01 assignment
- **WHEN** the ordered lookup reaches an absent, wrong-type or zero-state resource
- **THEN** the preview retains only the preceding successful levels and clears the remaining slots

#### Scenario: A single-resource lookup fails
- **WHEN** the name uses single-resource assignment and the first lookup fails
- **THEN** the preview returns four empty slots and a stored level count of one

#### Scenario: An exact dynamic owner recomputes its local box
- **WHEN** the owner receives supported boxes from the boundary callbacks
- **THEN** the preview merges the boxes in reverse array order and keeps the first encountered equal endpoint bits
- **AND** an empty union uses a one-centimeter half-extent from the supplied local translation

#### Scenario: An attached mesh owner refreshes its stored bounds
- **WHEN** an exact dynamic owner refreshes using explicit mesh, transform and child snapshots
- **THEN** the composed preview returns the local box, the world node box and the child tree union
- **AND** the parent action still considers the child tree union when the world node box compares equal

### Requirement: Mesh removal previews expose the direct notification sequence

The read-only preview SHALL use the current set array, the supplied mesh type index and
the owner cache flag. It SHALL distinguish a missing mesh class from a missing type index.
A supplied in-range index pointing at another class SHALL be refused. The preview SHALL
preserve serialized extents and leave a later bounds refresh as a separate operation.

#### Scenario: A cached owner has a registered mesh set
- **WHEN** the empty-name path resolves the mesh class and registered index
- **THEN** the preview reports owner cache-out, event 4 for the entire old array in order, removal at the resolved index and owner cache-in
- **AND** it reports the listener flag from the remaining entries

#### Scenario: A retained listener depends on runtime state
- **WHEN** no retained entry is known to listen and at least one listener result is unavailable
- **THEN** the preview reports the remaining listener flag as unknown

### Requirement: Retained physical bounds follow the final attachment and callback order

A read-only preview SHALL replay a supplied array of ordinary collider, rigid-body and
illumination callbacks in reverse array order with a shared output box. It SHALL accept
the complete native empty shape box and refuse malformed bounds used by the calculation.
An instance refreshed after template transfer SHALL use the supplied final attached sets
and pose. The preview SHALL preserve the serialized boxes and shapes.

#### Scenario: An attached dynamic owner becomes nonvisual
- **WHEN** an explicit refresh reaches its retained collider
- **THEN** the collider replaces the output box with the ordered union of its shape boxes scaled by the length of the first row of the supplied world basis
- **AND** a retained rigid body with a collider leaves that output box intact

#### Scenario: The same collider is attached directly to a template
- **WHEN** the direct template calculates its local node
- **THEN** its collider merges only overriding shapes into the output box without a world scale
- **AND** the template retains an empty union when no callback contributes a box

#### Scenario: Scaling an empty collider union generates reversed infinities
- **WHEN** a nonvisual collider scales its empty union to positive infinity at all lower endpoints and negative infinity at all upper endpoints
- **THEN** the preview preserves those callback output bits and the merge retains every aggregate endpoint
- **AND** an otherwise empty dynamic owner uses its local-translation fallback

#### Scenario: The world node setter runs before the parent boundary callback
- **WHEN** an attached dynamic owner's refresh writes a new world node and its child union
- **THEN** the immediate parent preview compares against that freshly stored child union
- **AND** when the node setter is skipped it uses the stored node and tree bits at entry

### Requirement: Dynamic parent propagation follows native tree setter order

The read-only chain preview SHALL use the computed owner tree, the stored tree at callback entry, and the supplied exact dynamic ancestor snapshots. It SHALL report ordered tree box and sphere writes and any context box write. It SHALL preserve the input snapshots. The preview assumes stable sibling order and callback inputs.

#### Scenario: The stored owner tree shares a face with the parent
- **WHEN** a parent endpoint equals the corresponding stored owner endpoint
- **THEN** the preview records the owner write before rebuilding the parent from its world node and ordered child trees
- **AND** the parent rebuild uses the freshly written child tree at that child's position
- **AND** propagation records a context box write if the rebuild reaches the context root

#### Scenario: The new tree extends past a parent with no shared old face
- **WHEN** the parent does not contain the new tree and shares no corresponding endpoint with the stored tree at entry
- **THEN** the preview records the widened parent write before the owner write and ends propagation

#### Scenario: The new tree fits within a parent with no shared old face
- **WHEN** the parent contains the new tree and shares no corresponding endpoint with the stored tree at entry
- **THEN** the preview records the owner write and ends propagation

### Requirement: Collider adaptation uses the active mode's owner bounds

The read-only adaptation preview SHALL use an explicit local node box or an explicit world tree box and inverse world matrix. It SHALL apply a positive finite runtime scale about the origin after converting a world tree box to local space. It SHALL refuse invalid inputs or a nonfinite result.

#### Scenario: The active collider uses the local node
- **WHEN** the caller supplies a local node box and scale
- **THEN** the preview scales that box directly

#### Scenario: The active collider uses the world tree
- **WHEN** the caller supplies a world tree box and inverse owner matrix
- **THEN** the preview transforms the world tree box by the supplied inverse and then applies the scale

#### Scenario: The active collider has an attached triangle or convex mesh
- **WHEN** the caller supplies a valid adaptation box and identifies the matching live mesh shape
- **THEN** the setter preview returns its local center in metres and requests no change to the mesh dimensions

### Requirement: LOD dependencies survive composed final saves
Before any backup, directory creation or output, saving SHALL recheck the mounted cache,
mount configuration, every used resource's identity and bytes, and the first stopping absence.
Merged plans SHALL retain every chain's guard. A transaction changing a guarded resource,
cache or stopping resource SHALL refuse; unrelated document changes SHALL remain composable.

#### Scenario: A late LOD override changes the calculation
- **WHEN** a used resource changes, becomes ambiguous or disappears after planning, or a stopping file appears
- **THEN** layer and template saves refuse atomically for installed and standalone outputs

#### Scenario: Two chain-dependent plans are merged
- **WHEN** two document plans use different LOD chains and the second chain changes before saving
- **THEN** the composed save refuses before creating either output or a backup

### Requirement: NPC edits preserve reviewed character bindings
NPC donor operations SHALL accept only a reviewed complete field list with known enum values,
null transient/guard entity proxies and fresh authored combat state. Historical NPC lists SHALL
remain readable without becoming editable donors. A replacement SHALL preserve the recipient's
species, gender, voice, animation/effect bindings and damage calculation type, and SHALL leave
all retained peers, bounds and poses unchanged.

#### Scenario: Replacing bravery without changing the actor
- **WHEN** a compatible NPC donor changes bravery while the recipient retains its character peers
- **THEN** only the NPC set changes and all unrelated bytes are preserved

#### Scenario: Donor changes the voice binding
- **WHEN** a replacement would change the recipient's voice binding
- **THEN** the plan is refused and the document stays unchanged

### Requirement: NPC presence changes require a checked metadata owner
NPC additions/removals SHALL refuse retained character systems whose presence transition is
unreviewed. Additions SHALL require the reviewed save envelope and pre-existing Inventory and
Interaction.

#### Scenario: Removing NPC from an animated character
- **WHEN** NPC removal leaves a retained character system such as Animation or CharacterMovement
- **THEN** the operation is refused

### Requirement: NPC removal keeps unindexed script targets protected
NPC removals SHALL require an unnamed owner with no incoming GUID/name dependencies.

#### Scenario: Removing a named NPC metadata set
- **WHEN** a named owner would otherwise qualify for NPC removal
- **THEN** the plan is refused because native Info/quest lookups may address that name

### Requirement: Final NPC saves retain semantic conditions
Every changed NPC plan SHALL use a mounted project snapshot. The final composed save SHALL
retain required peers and absence/name/isolation conditions, refusing atomically before
backups or writes if a condition no longer holds.

#### Scenario: A merged document starts referring to a stripped NPC owner
- **WHEN** an otherwise valid NPC removal is composed with an incoming entity reference
- **THEN** saving is refused before any backup or document write

#### Scenario: A late final state names an unnamed removal owner
- **WHEN** the final transaction names the owner whose NPC was removed
- **THEN** its name condition refuses the save atomically

### Requirement: Dialog donors preserve reviewed authored state
Dialog operations SHALL accept complete current-list donors with reviewed trade coefficients,
known and distinct teaching skills and reviewed ranges. Runtime dialogue/trade/crime state SHALL
be refused. A replacement SHALL preserve party/mob/slavery bindings and all retained peers.
Historical lists SHALL remain readable without becoming donors or aliases of current fields.

#### Scenario: Historical TradeCategory donor
- **WHEN** a caller copies a historical Dialog list containing TradeCategory
- **THEN** the donor is refused without modifying the document

#### Scenario: Replace teaching settings on an existing NPC
- **WHEN** a valid Dialog donor changes teaching settings on a compatible NPC owner
- **THEN** only Dialog changes and every retained peer, pose and bound stays unchanged

### Requirement: Dialog presence changes require neutral metadata owners
Dialog additions/removals SHALL require unnamed owners with scriptless Interaction and no
unreviewed character systems. Additions SHALL require the reviewed save envelope without
changing geometry flags. Removals SHALL refuse incoming GUID/name dependencies.

#### Scenario: Remove Dialog from an actor or scripted furniture
- **WHEN** removal leaves an actor system or a nonempty Interaction script binding
- **THEN** the operation is refused

### Requirement: Final Dialog saves recheck authored conditions
Changed Dialog plans SHALL require a mounted snapshot. The final composed save SHALL retain
Dialog presence, reviewed values, capabilities, names, scripts, required peers and their values,
party bindings, addition save flags and removal isolation, refusing before backups or writes.

#### Scenario: Late script or save-flag edit
- **WHEN** a final transaction adds an Interaction script or disables the required save flag around a Dialog addition
- **THEN** saving is refused atomically

#### Scenario: Late incoming link to a stripped Dialog owner
- **WHEN** another merged document references the owner whose Dialog was removed
- **THEN** saving is refused before any document is written

#### Scenario: Standalone Dialog output
- **WHEN** a changed Dialog document is saved to a standalone output
- **THEN** the reference checks assess that output as the final virtual source and leave installed inputs unchanged

#### Scenario: Merged staged dependency
- **WHEN** another standalone output introduces an incoming link to an owner whose Dialog was removed
- **THEN** the combined save is refused before any output is written

#### Scenario: Conflicting staged sources
- **WHEN** two outputs in one transaction claim the same virtual source
- **THEN** the transaction refuses instead of choosing a final document by output order

### Requirement: Damage donors preserve combat bindings
Damage operations SHALL accept current v78 donors with known stock-authored DamageType values
0..6, null Agressor, zero DamageBonus, unit DamageMultiplier and DamageAmount within 0..200.
Historical v77 sets SHALL remain readable and replaceable without becoming donors. Replacement
SHALL retain DamageType and DamageScript identity and every retained peer; system-owner changes
SHALL be refused. These authored limits SHALL NOT enlarge the general enum edit domains.

#### Scenario: Change a weapon's authored amount
- **WHEN** a compatible current donor changes DamageAmount within the reviewed envelope
- **THEN** the plan changes only Damage and retains the recipient's type, script and peer bytes

#### Scenario: A donor changes the attack script or carries runtime damage
- **WHEN** a donor changes DamageScript identity or carries Agressor, Bonus or Multiplier runtime state
- **THEN** the operation is refused without modifying the recipient

### Requirement: Damage and Door presence changes protect active owners
Damage/Door additions and removals SHALL require unnamed isolated metadata owners with scriptless
Interaction and only reviewed visual peers. Retained actor, weapon, projectile, collision,
navigation, graph and system sets SHALL be refused. Damage presence changes SHALL require neutral
authored values; Door presence changes SHALL require Closed.

#### Scenario: Strip Damage from a combat owner or Door from a physical door
- **WHEN** removal would leave a weapon/actor/projectile system or a door's collision/navigation peers
- **THEN** the plan is refused even if native missing-set accessors check null

### Requirement: Metadata transitions protect hierarchy-based Door discovery
Neutral Damage/Door owners SHALL be direct children of empty roots without children of their
own or template indirection. Planning and final saving SHALL check this independently of GUID
reference isolation.

#### Scenario: A late hierarchy change nests a metadata Door
- **WHEN** the final transaction reparents a metadata Door under another entity or gives it children
- **THEN** saving is refused even if the GUID reference graph is unchanged

### Requirement: Damage and Door additions respect native save relevance
Door additions SHALL require the reviewed relevance2 save envelope without changing geometry
flags. Damage relevance0 SHALL NOT require or manufacture that envelope. Removals SHALL retain
existing geometry and save flags.

#### Scenario: Add Damage to an unsaved metadata owner
- **WHEN** an otherwise eligible metadata owner has SaveGameRelevant=0
- **THEN** neutral Damage addition succeeds without changing that flag, while Door addition refuses

### Requirement: Door status edits preserve physical bindings
Door donors SHALL accept only native Open/Closed values. A change to Status SHALL require the
same unnamed isolated scriptless metadata owner policy as presence changes. Existing physical
doors SHALL retain Status, graph, navigation, collision and pose through donor operations.

#### Scenario: Set Open on a physical door without coordinating its graph
- **WHEN** a donor changes Status while the owner retains collision, mover or navigation systems
- **THEN** the operation is refused

### Requirement: Final Damage and Door saves recheck semantic and wire conditions
Changed Damage/Door plans SHALL require a mounted snapshot. The final composed save, including
standalone outputs, SHALL retain presence, reviewed values, type/script or planned Status bindings,
unchanged peer frames and string meanings, consistent outer class/version headers, neutral-owner
conditions, isolation and required save flags, refusing before backups or writes.

#### Scenario: A late edit changes a wrapper or peer's opaque magic
- **WHEN** a composed save changes an outer class/version header or a retained peer's wrapper bytes
- **THEN** saving is refused atomically

#### Scenario: A merged reference targets a stripped Damage/Door owner
- **WHEN** a merged document introduces an incoming GUID/name dependency to that owner
- **THEN** the entire save is refused before writing any document

### Requirement: CharacterMovement inspection preserves observed version and list distinctions
CharacterMovement inspection SHALL recognize only the four reviewed v79 property lists with
exact headers, types, order and scalar encodings. Historical AniVelocityInertia SHALL remain
distinct from current fields; absent levitation/fall-damping properties SHALL remain absent.
Schema acceptance SHALL NOT by itself authorize donor edits or define numeric edit domains.

#### Scenario: Inspect a historical movement list
- **WHEN** a v79 CharacterMovement set contains the reviewed historical AniVelocityInertia list
- **THEN** inspection reports that layout and unchanged writing preserves its field and missing newer fields

### Requirement: Movement schema refusals preserve original data
Unreviewed movement headers, lists and scalar encodings SHALL produce a schema refusal without
rewriting the object. Signed finite floats SHALL remain readable; nonfinite values SHALL be
refused by typed validation while their original property bytes remain unchanged.

#### Scenario: Negative stock fall deceleration
- **WHEN** a reviewed movement list contains FallXZDecceleration=-2000
- **THEN** inspection accepts its finite encoding without treating its sign as an edit-policy violation

#### Scenario: Invalid scalar or header
- **WHEN** a movement field has a malformed encoding, nonfinite float or unreviewed header
- **THEN** schema inspection refuses and retains the input bytes

### Requirement: Movement donors use complete reviewed tuning profiles
Changed CharacterMovement replacements SHALL use complete current/fresh donors from the exact
reviewed 22-profile catalogue. Recipients SHALL use current profiles or the separately reviewed
missing-field upgrade below. Individual field observations SHALL NOT form independent numeric
ranges. Historical donors, arbitrary mixtures and experimental scaling SHALL remain refused
without changing their readable bytes.

#### Scenario: Scale a stock forward maximum by an experimental factor
- **WHEN** a donor changes only ForwardSpeedMax to 0.75 times its original value
- **THEN** the changed donor is refused unless its entire authored profile is explicitly reviewed

### Requirement: Movement replacements retain actor tuning and bindings
A changed current-list Movement operation SHALL replace that class alone, preserve all 55 non-speed fields,
the forward maximum's exact bits, and its complete wrapper/header. The selected complete tuple's
maxima SHALL be positive and not exceed the retained forward cap. Required actor peers SHALL remain
present, other owner classes SHALL be reviewed, and all retained peer frames, poses and bounds
SHALL remain unchanged. These offline authoring checks SHALL NOT imply runtime compatibility.

#### Scenario: Transfer a correlated side/back speed tuple
- **WHEN** two complete reviewed current profiles differ only in eligible side/back maxima
- **THEN** replacement may change those maxima while retaining the recipient's body, animations,
  voice, acceleration, jump/climb/water/slope settings and every unrelated byte

#### Scenario: Donor changes the Movement wrapper
- **WHEN** the donor changes an outer magic or header in addition to its eligible speed tuple
- **THEN** the replacement is refused atomically

### Requirement: Movement missing-field upgrades preserve initialized state
Upgrades from the exact WithoutFallDampingAndLevitation, WithoutLevitationModifier and
LegacyAnimationInertia lists SHALL retain every existing registered property and wrapper byte
and add only omitted fields with their native PostInitializeProperties bits. The complete result
SHALL belong to the reviewed 22-profile catalogue. The same actor peer and final composed-save
guards SHALL apply.

#### Scenario: Fill an omitted levitation modifier
- **WHEN** a reviewed recipient lacks only LevitationModifier and the unchanged common fields
  plus the exact native default match a complete approved donor
- **THEN** replacement adds only LevitationModifier=0.75 (raw little-endian 0000403f),
  retaining existing fields, peers, wrappers and envelopes

#### Scenario: Fill the omitted damping pair and levitation modifier
- **WHEN** the reviewed recipient also lacks FallXZDecceleration and FallXZDeccelerationWarmUpTime
- **THEN** upgrade adds only the three native defaults: LevitationModifier=0.75 (0000403f),
  FallXZDecceleration=-2000 (0000fac4) and warm-up=0.2 (cdcc4c3e), with all existing fields unchanged

### Requirement: Movement upgrades drop only the natively skipped inertia field
The only property an upgrade MAY drop is the unregistered AniVelocityInertia of the
LegacyAnimationInertia list: the native reader resolves no property for it and discards
exactly its payload. Its value SHALL NOT be transferred to or aliased as another field.

#### Scenario: Upgrade the historical animation inertia list
- **WHEN** a reviewed LegacyAnimationInertia recipient's registered fields plus the three native
  defaults match a complete approved donor
- **THEN** upgrade drops only AniVelocityInertia and adds the three defaults, retaining every
  other existing field, peer, wrapper and envelope; the loaded native state is unchanged

#### Scenario: Simultaneous tuning change or dropped registered field
- **WHEN** an upgrade would also change or drop an existing registered property
- **THEN** the operation refuses atomically and preserves the historical document

### Requirement: Movement presence and other legacy transitions need separate review
The profile SHALL refuse Movement additions/removals, mixed set edits and every historical
transition outside the three checked missing-field upgrades.
Replacement/upgrade evidence SHALL NOT be counted as successful actor construction, removal
or presence cycles. Co-occurrence of the thirteen actor peers SHALL NOT alone authorize addition.

#### Scenario: Remove Movement from an actor
- **WHEN** removal is requested for an existing movement owner
- **THEN** the current profile refuses instead of leaving unchecked native actor consumers behind

### Requirement: Final Movement saves retain exact authored conditions
Changed Movement plans SHALL require a mounted snapshot. Before backups or writes, the final
composed save SHALL retain planned set frames and string meanings, the owner and ancestor
envelopes, hierarchy/context metadata, and uniquely resolved acyclic creator/template binding
chains with their exact frames, envelopes and string meanings. Standalone outputs SHALL be
assessed as their opened virtual source.

#### Scenario: A merged edit changes the creator template
- **WHEN** another document in the transaction changes a retained creator's tuning, peers,
  wrappers, pose, name, strings or hierarchy
- **THEN** the complete save is refused before any backup or document write

#### Scenario: Missing creator behind a scalar candidate
- **WHEN** the recipient's numbers match an eligible replacement but its creator cannot resolve
- **THEN** the changed operation refuses instead of dropping the creator guard

#### Scenario: Late owner or ancestor edit
- **WHEN** the final composed state changes planned tuning, wrappers, flags, pose, names,
  ancestry, template indirection or retained string meanings
- **THEN** the Movement guard refuses the final save atomically

### Requirement: CombatSystem replacements resolve reviewed combat names
Only CombatSpecies, ActiveFightAI and PassiveFightAI MAY change. CombatSpecies SHALL be nonempty
and resolve in the mounted combat species library; each FightAI SHALL be empty (style default)
or resolve case-insensitively in the selected species.

#### Scenario: Change an NPC's combat settings
- **WHEN** a compatible donor changes one of the three combat names to a resolving value
- **THEN** only CombatSystem changes, retaining every peer, bound, pose and wrapper byte

#### Scenario: Unknown species or FightAI
- **WHEN** the selected species is empty/missing or a nonempty FightAI is absent from its list
- **THEN** the replacement refuses without changing the recipient

### Requirement: CombatSystem replacements retain authored state and wrappers
Donors SHALL use the exact reviewed schema/rendering data, FightAIMode zero, null ActiveAttacker
and empty FightVoice. All fields outside the three combat names and complete wrappers SHALL
match the recipient. Retained peers SHALL remain unchanged without gaining edit authorization.

#### Scenario: Donor changes a frozen field or outer magic
- **WHEN** the donor changes FightVoice, FightAIMode, ActiveAttacker or the outer wrapper
- **THEN** replacement refuses without modifying the recipient

### Requirement: CombatSystem presence and Item edits remain refused
Changed CombatSystem operations SHALL replace that class alone on an NPC owner without Item.
The profile SHALL refuse CombatSystem additions/removals, changes on Item owners and mixed
set edits. Inspection and exact no-ops SHALL preserve stock unresolved test names without
repair; they SHALL NOT authorize changed replacements or actor construction.

#### Scenario: Remove CombatSystem or edit an Item body part
- **WHEN** a presence change or changed Item-owner replacement is requested
- **THEN** the operation refuses even when the missing-set accessor itself checks null

### Requirement: Final CombatSystem saves recheck mounted resolution
Changed CombatSystem plans SHALL require a mounted snapshot. Before backups or writes, the final
composed save SHALL recheck the three names against the effective mounted combat library.
Library writes SHALL remain outside the document transaction scope.

#### Scenario: Late library edit invalidates a planned combat name
- **WHEN** the library changes on disk and a planned name stops resolving
- **THEN** the complete save refuses before any backup or write

### Requirement: Final CombatSystem saves retain exact authored conditions
Planned set/peer frames, string meanings and owner/ancestor envelopes and hierarchy SHALL
remain exact. Standalone outputs SHALL be assessed as their opened virtual source. These
offline checks SHALL NOT imply runtime animation, combat balance or existing-save compatibility.

#### Scenario: Late retained peer or owner change
- **WHEN** the final state changes a peer frame, string binding, owner envelope or hierarchy
- **THEN** the CombatSystem guard refuses the save atomically

### Requirement: Skills inspection distinguishes project base values from runtime modifiers
Skills inspection SHALL accept only the observed exact headers, empty ordinary property list
and matching outer/payload versions 1/1 or 4/4 with 34 little-endian signed base longs.
Inspection SHALL NOT manufacture the separate runtime modifier array or by itself approve donor operations.

#### Scenario: Read an observed Skills payload
- **WHEN** a reviewed v1 or v4 project Skills set contains 138 class-data bytes
- **THEN** inspection returns its original version and all 34 signed base values without rewriting

### Requirement: Skills schema refusals preserve authored data
Unreviewed Skills headers, nonempty lists, mismatched versions, historical 2/3 layouts,
arbitrary versions and incorrect payload lengths SHALL refuse without rewriting the object.
Signed values SHALL remain readable without creating numeric edit domains.

#### Scenario: A stock negative protection value
- **WHEN** an otherwise reviewed Skills payload contains protection -1
- **THEN** inspection preserves that signed value and its exact bytes without repairing it

#### Scenario: A historical 35-word layout or extra payload tail
- **WHEN** the payload uses the unobserved 2/3 layout or has extra/truncated bytes
- **THEN** the strict schema refuses and leaves the original object unchanged

### Requirement: Skills replacements follow the native value-domain rule table
Skills replacements SHALL change only the 34 base words of an existing set, keep its version,
headers, empty list and wrapper bytes, and judge only changed words: each SHALL be non-negative,
at least the native min, at most the positive native max (otherwise 1,000,000; level 2929).
Unchanged authored outliers SHALL be kept.

#### Scenario: Raise an NPC's strength within the native maximum
- **WHEN** a self-derived donor changes only strength from 50 to 150
- **THEN** only the Skills set changes and every other word, peer and wrapper byte is retained

#### Scenario: Donor carries a new negative protection or a level-up XP value
- **WHEN** a changed word becomes -1, exceeds its native max, or XP reaches the next-level threshold
- **THEN** planning refuses with the violated rule and the input is unchanged

#### Scenario: Recipient keeps an authored outlier
- **WHEN** a recipient with authored level 0 or max HP 0 has only its strength changed
- **THEN** the replacement is accepted and the outlier words stay unchanged

### Requirement: Skills replacements keep HP, MP and level couplings
When current or max HP changes, max HP SHALL be at least 1 and current HP SHALL NOT exceed it.
When current or max MP changes, current MP SHALL NOT exceed max MP. When level or XP changes,
level SHALL be at least 1 and XP SHALL stay below 250*(level+1)*(level+2).

#### Scenario: Current HP above the new maximum
- **WHEN** a donor lowers max HP below the unchanged current HP
- **THEN** planning refuses with the HP rule

### Requirement: Skills presence, Item owners and mixed edits remain refused
Changed Skills operations SHALL replace that class alone on an NPC owner without Item and with
reviewed peers. Additions, removals and mixed edits SHALL refuse; plans SHALL require a project
reference snapshot.

#### Scenario: Remove Skills or edit an Item body part
- **WHEN** a Skills removal/addition or a changed replacement on an Item owner is requested
- **THEN** the operation refuses before any write

### Requirement: Final Skills saves retain exact authored conditions
Before backups or writes, the final composed save SHALL recheck planned set/peer frames, string
meanings, owner/ancestor envelopes, hierarchy and the rule table. These offline checks SHALL NOT
imply runtime balance, level-up behaviour or existing-save compatibility.

#### Scenario: Late document change after planning
- **WHEN** the final state differs from the planned frames, strings or owner envelope
- **THEN** the Skills guard refuses the save atomically and the target stays unchanged

### Requirement: Party inspection accepts only observed payloads
Party inspection SHALL accept the observed v3 layouts (with or without AutoRejoin) whose class
data is an empty-or-named party string, an IsLeader byte 0/1 and a present owner proxy, and the
exact legacy v1/v2 test payloads. Other versions, lengths and lists SHALL refuse unchanged.

#### Scenario: Read a stock v3 Party set
- **WHEN** a project NPC carries the 28-byte v3 payload with an empty name and its own proxy
- **THEN** inspection reports the layout and member data without changing any byte

### Requirement: Party replacements change only the four plain properties
Party replacements SHALL change only PartyMemberType (0..6, container header kept), Waiting and
AutoRejoin (byte 0/1, AutoRejoin only where present) and PartyArea (empty or an exact,
case-sensitive eCArea_StringProperty_PS name of the mounted project) of an existing v3 set on an
NPC owner (PC_Hero included). Party name, IsLeader and the owner proxy SHALL stay byte-exact;
legacy v1/v2 sets SHALL NOT be editable.

#### Scenario: Make an NPC wait or restrict it to a real area
- **WHEN** a self-derived donor changes only Waiting, or PartyArea to an existing area name
- **THEN** only that property changes and class data, peers and wrappers are retained

#### Scenario: Unknown member type or misspelled area
- **WHEN** a donor sets PartyMemberType 7 or a PartyArea that no area set names exactly
- **THEN** planning refuses before any write, because such an area silences the NPC's infos

### Requirement: Party presence and mixed edits remain refused
Party additions, removals, mixed edits with other classes and replacements without a project
reference snapshot SHALL refuse.

#### Scenario: Remove Party from an NPC
- **WHEN** a Party removal or addition is requested
- **THEN** the operation refuses before any write

### Requirement: Final Party saves recheck rules and project areas
Before backups or writes, the final composed save SHALL recheck planned set/peer frames, string
meanings, owner/ancestor envelopes and the rule table, and SHALL recheck a changed PartyArea
against the areas of the final merged project. These offline checks SHALL NOT imply runtime
party behaviour or existing-save compatibility.

#### Scenario: A merged edit removes the planned area
- **WHEN** the same transaction drops the area name or deletes the document that defines it
- **THEN** the Party guard refuses the save atomically and every target stays unchanged

### Requirement: ScriptRoutine inspection preserves current and legacy layouts
Inspection SHALL accept only the seven reviewed property lists, exact headers, class version 1
and u16-only class data. Runtime AI state and legacy Action/LockDamageInterrupt fields SHALL
remain readable without gaining edit authorization. Exact document no-ops SHALL preserve
stock invalid or absent Routine names without repair.

#### Scenario: Inspect a legacy routine or a stock unregistered name
- **WHEN** an observed legacy list or a Routine named Rtn_Titan is read and written unchanged
- **THEN** all original bytes are retained, without aliasing Rtn_Titan to a registered routine

### Requirement: ScriptRoutine replacements change only a reviewed start script
Changed replacements SHALL use one of the four current lists and change only Routine on an
NPC owner, including PC_Hero, without Item and with reviewed retained peers.
Every runtime property, wrapper and class-data byte SHALL remain unchanged. Self-derived
donors that append strings SHALL retain all existing string indices, including duplicates.

#### Scenario: Append a new routine name to a table containing duplicates
- **WHEN** a self-derived donor appends Rtn_Player to the exact recipient string pool
- **THEN** only Routine changes and duplicate name/value indices in retained fields stay exact

### Requirement: Routine names follow the reviewed native domain
The old and new names SHALL be present and nonempty; the new name SHALL exactly equal
ContinueRoutine or one of the 30 reviewed Script_Game Rtn_* registrations. An unregistered
old name MAY be replaced. Case and whitespace variants SHALL NOT become aliases.

#### Scenario: Replace a stock unregistered start script
- **WHEN** a compatible NPC donor replaces Rtn_Titan with Rtn_Titan_01
- **THEN** the replacement is accepted and only the Routine proxy value changes

#### Scenario: Choose a different registered script or edit runtime state
- **WHEN** a donor uses GetXPNext, a case/whitespace variant of Rtn_Player, an empty/absent name,
  fills an absent Routine, changes TaskTime/LockAIResult, or changes the current property list
- **THEN** the changed replacement refuses without writing the document

### Requirement: ScriptRoutine presence and mixed edits remain refused
ScriptRoutine additions, removals, changed legacy/non-NPC replacements and mixed edits with
other classes SHALL refuse. Changed plans SHALL require a mounted project snapshot. Retained
actor peers SHALL NOT gain edit authorization through this replacement profile.

#### Scenario: Remove the routine set or replace it on a system owner
- **WHEN** a presence change or changed non-NPC replacement is requested
- **THEN** the operation refuses before any write

### Requirement: Final ScriptRoutine saves recheck exact authored conditions
Before backups or writes, the final composed save SHALL recheck planned set/peer frames,
string meanings, owner/ancestor envelopes, hierarchy and the Routine rules. Standalone
outputs SHALL be assessed as their opened virtual source. These offline checks SHALL NOT
imply runtime AI behaviour or existing-save compatibility.

#### Scenario: Late routine, owner or peer edit
- **WHEN** the final state changes the planned Routine, runtime values, peer presence/frames,
  string bindings, owner envelope or ancestry
- **THEN** the ScriptRoutine guard refuses atomically with every target unchanged and no backup

### Requirement: Effect inspection preserves observed project layouts
Effect inspection SHALL accept only the four reviewed v1 property lists, exact envelope and
u16-only class data. Absent historical fields, empty effect names, raw enum values and unordered
Range1 pairs SHALL remain distinct and unchanged. Inspection SHALL NOT enable donor edits,
resolve names or manufacture the separate Enabled-only native save payload.

#### Scenario: Inspect a historical Effect list with descending range endpoints
- **WHEN** a reviewed list lacks quality or target fields and contains SecondsBetweenRepeats (40,15)
- **THEN** inspection preserves the absent fields and range bytes without insertion or sorting

#### Scenario: Malformed Effect envelope or value
- **WHEN** a set has an unreviewed class version/list, extra class-data bytes or malformed typed value
- **THEN** the strict schema refuses and leaves the object unchanged

### Requirement: Effect replacements change only the five approved fields
Changed Effect operations SHALL replace only a current 15-field set. Only Effect, EffectMedium,
EffectHigh, Offset and Enabled MAY differ. Offset SHALL be a finite f32 vector and Enabled a
canonical bool. All other values, property metadata indices, wrappers and class data SHALL stay
byte-exact. Self-derived donors with appended names SHALL retain duplicate string indices.

#### Scenario: Change names and offset without touching loop configuration
- **WHEN** a compatible donor changes the three names, Offset and Enabled
- **THEN** only those five value payloads change; modes, Static, ranges and all peers stay exact

### Requirement: Effect owners and target modes remain constrained
Changed replacements SHALL require reviewed unchanged peers, no Item/Projectile, TargetMode Self,
an absent TargetScript proxy, DecayMode/StopMode Decay and a known LoopMode (0..2) kept unchanged.
Presence, mixed edits and changed historical lists SHALL refuse. Exact no-ops SHALL preserve
historical/special sets without repairing them or authorizing their modification.

#### Scenario: Change an effect on a kill-mode caster or projectile
- **WHEN** a changed donor targets StopMode Kill, a script/parent target or an Item/Projectile owner
- **THEN** planning refuses before any write

### Requirement: Changed effect names use the mounted native catalogue
A changed nonempty name SHALL resolve by ASCII lowercase extensionless key in the effective
mounted compiled_effects.bin. Lookup SHALL NOT trim whitespace or strip an extension from a
requested name. Empty names MAY retain native fallback/no-main semantics. Unchanged unresolved
names MAY remain. Sequence bodies and transitive dependencies SHALL remain outside this profile.

#### Scenario: Set a quality-specific effect or keep an old unresolved name
- **WHEN** a donor uses a resolving mixed-case name, clears a quality name, or leaves an unresolved name unchanged while changing Enabled
- **THEN** the name rule accepts it without normalizing any retained value

#### Scenario: Unknown name or unreviewed catalogue framing
- **WHEN** a changed name does not resolve or the library has duplicate keys, non-ASCII/path titles, invalid indices/counts or trailing bytes
- **THEN** the replacement refuses without writing

### Requirement: Final Effect saves recheck planned state and fresh library names
Changed Effect plans SHALL require a mounted project snapshot. Before backups/writes, the final
composed save SHALL retain planned set/peer frames, string meanings and owner/ancestor envelopes
and hierarchy, and recheck value rules against a freshly read effective library. Standalone
outputs SHALL use their opened virtual source. Library writes SHALL remain outside document scope.

#### Scenario: A library edit invalidates a cached effect name
- **WHEN** the planned owner is unchanged but its new name disappears from the mounted library
- **THEN** installed and standalone saves refuse with no backup or output, even if the plan-time cache still resolves it

#### Scenario: Late retained frame or envelope edit
- **WHEN** the final document changes planned values, peer presence, wrappers, metadata indices, string meanings, owner or ancestor state
- **THEN** the Effect guard refuses atomically; offline acceptance implies no runtime or old-save compatibility result

### Requirement: MapInfo and Map inspection preserves observed project layouts
Inspection SHALL accept only the reviewed gCMapInfo_PS v1 (3 fields, u16 1) and gCMap_PS v2
(8 fields, u16 2) lists with exact envelopes and gCMapEntry elements (u16 201, Entity name proxy,
Overlay). Marker entity names, bitmap names and localisation keys SHALL NOT be resolved by schema
acceptance.

#### Scenario: Inspect a stock map item and a quest marker
- **WHEN** a mounted map item with a {PC_Hero} marker or a FreePoint with MapInfo is inspected
- **THEN** its typed values decode and an exact no-op writes the original bytes

### Requirement: MapInfo and Map replacements change only reviewed values
Only an existing set MAY be replaced; adding, removing or mixing with other set edits SHALL refuse.
A changed MapImage SHALL be a stock marker bitmap, ToolTip empty or a mounted localisation key,
Title a nonempty mounted key, Priority 0..=2147483647, CanUse absent or a registered CanUse script
(exact case), and the bounds finite with width > 0 and height < 0. Unchanged stock values SHALL be
retained without review.

#### Scenario: Change every reviewed map value on a stock item
- **WHEN** a donor changes Title, both bounds, CanUse and Priority of a mounted map item
- **THEN** only those five value payloads change and the peers stay exact

#### Scenario: Unknown key, script or bitmap
- **WHEN** a changed value is an unresolved key, an unregistered or differently cased script, a non-stock MapImage, inverted bounds or a negative Priority
- **THEN** planning refuses without writing

### Requirement: Map markers and images stay frozen
Marker, Image, DefaultMarkerImage, property metadata, class data and wrappers SHALL stay byte-exact.
Frozen Marker names SHALL NOT be treated as donor name dependencies, because stock {PC_Hero} is
runtime-bound and ambiguous in the mounted corpus.

#### Scenario: Replace a map whose marker names an ambiguous hero
- **WHEN** a mounted map item with a {PC_Hero} marker is replaced by an exact or value-changed donor
- **THEN** planning accepts it and the marker bytes stay unchanged; a changed Marker or Image refuses

### Requirement: MapInfo and Map owners remain constrained
MapInfo replacements SHALL require an owner with gCNPC_PS or gCAIHelper_FreePoint_PS and only the
reviewed unchanged peers; Map replacements SHALL require gCItem_PS and the reviewed map-item peers.

#### Scenario: Map set on an NPC or MapInfo on an item
- **WHEN** the owner lacks the required peer or carries an unreviewed one
- **THEN** planning refuses before any write

### Requirement: Final MapInfo and Map saves recheck planned state and fresh localisation
Changed plans SHALL require a mounted project snapshot. Before backups/writes, the final composed
save SHALL retain planned set/peer frames, string meanings, owner/ancestor envelope and hierarchy,
and recheck the value rules against a freshly loaded localisation catalogue. A transaction that
also writes compiled string tables SHALL refuse.

#### Scenario: A localisation edit removes a planned key
- **WHEN** the planned owner is unchanged but its new key, loc.ini or its table is missing at save time
- **THEN** installed and standalone saves refuse with no backup or output; offline acceptance implies no runtime marker or old-save compatibility result

### Requirement: Projectile2 inspection preserves observed project layouts
Inspection SHALL accept only the reviewed gCProjectile2_PS v1 header with empty class data, one of
the four observed property lists (Current, WithoutSpining, WithoutDistanceToImpact,
WithoutSweepTest) and exact embedded gCFlightPathBallistic/gCFlightPathSeeking objects (version
201, empty class data, exact fields). Script, effect and target names SHALL NOT be resolved by
schema acceptance.

#### Scenario: Inspect a stock arrow and the legacy event projectile
- **WHEN** a mounted arrow item or the legacy Seeking event template is inspected
- **THEN** its typed values decode and an exact no-op writes the original bytes

### Requirement: Projectile2 replacements change only reviewed values
Only an existing set MAY be replaced with the same property list; adding, removing, adding
properties and mixing with other set edits SHALL refuse. StartVelocity and SweepTestRadius SHALL be
finite and > 0; PivotOffset, PivotStuckOffset, SpiningSpeed and the three Ballistic floats finite;
bools canonical. Unchanged stock values SHALL be retained without review.

#### Scenario: Change the reviewed flight values of a stock arrow
- **WHEN** a donor changes velocity, pivots, sweep flag, Ballistic gravity, ShootEffect and OnHitScript
- **THEN** only those value payloads change and the peers stay exact

### Requirement: Projectile2 effect and script names resolve against mounted data
A changed ShootEffect SHALL be empty or a key of the mounted effect library (lowercase match, no
trimming); a changed script SHALL be absent or a registered stock name of the same role, generated
from the Script_Game census.

#### Scenario: Use a crossbow release effect and a missile hit script
- **WHEN** a donor sets a mounted effect key and a registered OnHit stock script
- **THEN** planning accepts it; a differently cased or unregistered script refuses

#### Scenario: Unknown effect, unregistered script or frozen flight path
- **WHEN** a changed value is an unresolved effect, an unregistered or wrong-role script, a changed FlightPathType or DistanceToImpact
- **THEN** planning refuses without writing

### Requirement: Projectile2 flight path selection and runtime state stay frozen
FlightPathType, FlightPathSeeking, DistanceToImpact, property metadata, embedded headers, class
data and wrappers SHALL stay byte-exact; the legacy WithoutSweepTest layout SHALL refuse every edit.

#### Scenario: Switch an arrow to the seeking flight path
- **WHEN** a donor changes FlightPathType, the Seeking target or DistanceToImpact
- **THEN** planning refuses without writing

### Requirement: Projectile2 owners remain constrained
Replacements SHALL require that the other sets of the owner form one of the seven reviewed stock
peer signatures and stay unchanged.

#### Scenario: Projectile on an NPC
- **WHEN** the owner carries an unreviewed peer or a combination not seen in stock
- **THEN** planning refuses before any write

### Requirement: Final Projectile2 saves recheck planned state and a fresh effect library
Changed plans SHALL require a mounted project snapshot. Before backups/writes, the final composed
save SHALL retain planned set/peer frames, string meanings, owner/ancestor envelope and hierarchy,
and recheck the value rules against a freshly loaded effect library.

#### Scenario: The effect library loses a planned effect
- **WHEN** the planned owner is unchanged but its new ShootEffect or the library is missing at save time
- **THEN** installed and standalone saves refuse with no backup or output; offline acceptance implies no runtime flight or old-save compatibility result

### Requirement: WaterZone replacements constrain owners and presence
Only an existing gCWaterZone_PS in a layer MAY be replaced as the sole set edit, with the reviewed
v79 schema, class data u16 1 and exact peer signature {eCMesh_PS, eCIlluminated_PS}.
Other owners and presence changes SHALL refuse.

#### Scenario: Replace water contact tuning on a stock-shaped owner
- **WHEN** a donor changes the approved fields and preserves SubZones, Emitter and peers
- **THEN** planning accepts it; presence, template-owner and mixed edits refuse

### Requirement: WaterZone values use reviewed domains
Changes MAY affect canonical UseWadeMovement, finite positive DepthRange, exact stock EffectMaterial
{water, lava, fog}, absent or registered OnTouchLava OnContact, and empty or uniquely resolved
stock EmitterTemplate. Changed values outside these domains SHALL refuse.

#### Scenario: Reject an unknown contact script or template
- **WHEN** a changed script or template is outside its exact stock domain or a changed template is unresolved
- **THEN** planning refuses without writing

### Requirement: WaterZone geometry and runtime state remain frozen
SubZones, Emitter, property metadata and wrappers SHALL remain byte-exact. Unchanged stock values,
including unresolved runtime Emitter targets, SHALL be retained.

#### Scenario: Keep an unresolved runtime emitter
- **WHEN** approved values change while the original missing Emitter is retained
- **THEN** planning accepts it; changing Emitter or SubZones refuses

#### Scenario: Replace all five reviewed values on a stock WaterZone
- **WHEN** a mounted layer owner's five editable fields are replaced by different approved values
- **THEN** only those payloads and any newly appended strings change; original string indices, wrappers, peers, SubZones, Emitter, bounds, poses and unrelated entities stay exact

### Requirement: Final WaterZone saves recheck mounted templates and planned owner state
A mounted project snapshot SHALL be required. Before backups/writes the final composed save
SHALL retain planned set/peer frames, string meanings, owner/ancestor envelope and hierarchy,
and recheck value rules using the final merged mounted template graph.

#### Scenario: Save a WaterZone with a planned emitter template
- **WHEN** the approved EmitterTemplate resolves uniquely in the final graph and all planned state remains exact
- **THEN** the guarded layer save and byte-exact restore succeed; offline acceptance implies no runtime water or old-save compatibility result

#### Scenario: Late owner edits or loss of a composed template target
- **WHEN** planned owner frames, string meanings or envelope change, or the chosen template is removed, rebound or duplicated in the final transaction
- **THEN** installed and staged saves refuse before creating backups or writing any output

#### Scenario: Compose an unrelated emitter template value change
- **WHEN** an unrelated template value changes while the chosen GUID remains unique and all planned WaterZone state stays exact
- **THEN** the composed installed or staged save succeeds and both documents restore byte-exactly

### Requirement: System-owner inspection preserves native project schemas
Read-only inspection SHALL accept only the reviewed Clock v74 eight-field list, GameScript v1
seven-script list and SectorPersistence v1 empty property list, exact observed headers and
complete class data. Clock's exported but unregistered trigger accessors SHALL NOT become fields.

#### Scenario: Inspect the five stock World_MCP system owners
- **WHEN** their system sets are inspected and ordinary properties are rewritten unchanged
- **THEN** typed values, class data, string indices and whole document bytes remain exact, without enabling structural edit profiles

### Requirement: SectorPersistence inspection retains registry policy boundaries
SectorPersistence inspection SHALL reuse the strict registry payload decoder and its version,
count, string-index, canonical-flag and case-insensitive duplicate checks. Inspection SHALL NOT
relax the generic donor refusal or authorize independent sector-name edits.

#### Scenario: Inspect duplicate persisted sector names
- **WHEN** a persistence payload repeats a sector name with different casing
- **THEN** strict inspection refuses it, as the existing registry decoder does

### Requirement: Clock value replacements change only initial time
Clock value replacements SHALL require the reviewed v74 schema and final Hour 0..23,
Minute/Second 0..59. SecondsPlayed, DaysPlayed, Year, Day, Factor and property metadata SHALL
stay byte-exact. Unchanged frozen values SHALL NOT be normalized to the observed stock defaults.

#### Scenario: Change initial time while preserving authored counters and Factor
- **WHEN** only the approved time values change within range
- **THEN** value validation accepts them and reports only changed time fields; frozen values and metadata indices remain exact

#### Scenario: Change Factor or exceed the initial-time domain
- **WHEN** Factor changes or a final time field is outside its approved range
- **THEN** value validation refuses before any plan is written

### Requirement: Clock edits remain bound to reviewed world owners
Clock structural edits SHALL require a layer World_MCP with reviewed unchanged peers, uniquely
bound to its world through a selected SysDyn sector of the mounted registry. World_MCP uniqueness
SHALL be scoped to that world. Presence, template and mixed set edits SHALL
refuse. Generic GameScript/Persistence edits SHALL remain disabled; dedicated registry operations
retain their own policies.

#### Scenario: Time-only donor on an unrelated entity
- **WHEN** its name, world binding or peers do not satisfy the reviewed world-owner policy
- **THEN** structural planning refuses even if the Clock values pass validation

#### Scenario: Same MCP name in independent worlds
- **WHEN** each world has its own unique source binding and World_MCP identity
- **THEN** Clock planning accepts those owners despite the globally repeated name

#### Scenario: Retained opaque billboard peer
- **WHEN** a reviewed Clock owner includes eCSpeedTreeBBMesh_PS with opaque raw class data
- **THEN** a time replacement validates its properties and retains the raw data, wrappers and string bindings byte-exactly
- **AND** generic billboard donor transfer remains refused and a late peer change blocks final saving

### Requirement: Final Clock saves retain planned state and world binding
Before backups or writes the composed Clock save SHALL recheck planned set/peer frames, string
meanings, owner/ancestor envelope, hierarchy and final registry world/source binding.
New composed registry sources SHALL retain native virtual-path spelling separately from
case-insensitive reference keys so that case-sensitive system-sector classification is preserved.

#### Scenario: A composed registry change rebinds the system layer
- **WHEN** the planned Clock bytes stay exact but the world/source binding changes
- **THEN** final installed and staged saves refuse atomically

#### Scenario: Compose an unrelated registry comment change
- **WHEN** the registry text changes only in a comment and the planned Clock state and world/source binding remain exact
- **THEN** the composed save succeeds and both documents restore byte-exactly

#### Scenario: Compose another SysDyn sector
- **WHEN** a new registered SysDyn sector makes system-sector selection ambiguous
- **THEN** installed and staged saves preserve its native name during assessment and refuse before backups or writes

#### Scenario: Removing an override reveals a differently spelled sector
- **WHEN** a composed override removal reveals a packed sector whose native name loses the SysDyn role
- **THEN** final registry assessment uses the revealed name and refuses before backups or writes
- **AND** revealing an identical sector with the retained SysDyn name can save and restore exactly

### Requirement: Legacy Focus inspection remains read-only
Legacy gCFocus_PS inspection SHALL validate the observed complete v44 header, ordered 80-field
schema, property versions and two-byte class data. It SHALL retain unresolved enum values as raw
u32 bits without assigning a native type ID, adding enum choices or enabling structural edits.

#### Scenario: Inspect historical Focus enum bits
- **WHEN** the complete reviewed serialized schema contains an unresolved enum value
- **THEN** inspection preserves its exact bits without interpreting it as a reviewed selectable choice

#### Scenario: Attempt a generic Focus edit
- **WHEN** a caller requests add, remove, exact replacement or changed replacement of legacy Focus
- **THEN** structural planning refuses even when donor serialization and read-only inspection succeed

#### Scenario: Unreviewed Focus layout
- **WHEN** its header, field order/type/version, class data or typed encoding differs from the reviewed schema
- **THEN** strict inspection refuses without changing the input bytes

### Requirement: Collider wire inspection is separate from edit eligibility
Strict read-only collider inspection SHALL validate the reviewed PS v63 and nested shape v74
headers, exact current/historical property lists, nested classes, object counts, mesh indices,
ObjectRefBase version and complete shape payload framing. It SHALL preserve historical field
names and existing raw geometry/cache bits without enabling generic collider set edits.

#### Scenario: Inspect a historical collider property list
- **WHEN** its fields match a reviewed missing-field or EnabledAsClimbTarget layout
- **THEN** inspection accepts that layout unchanged without inserting fields or aliasing old names

#### Scenario: Raw nonfinite geometry or cache components
- **WHEN** the reviewed wire contains nonfinite raw float components
- **THEN** read-only inspection reports their region, offset and exact bits while preserving the input
- **AND** inspection does not establish eligibility for geometric editing

#### Scenario: Invalid nested shape framing
- **WHEN** a nested class, version, index, count or payload length violates the reviewed wire
- **THEN** strict inspection refuses and leaves the document unchanged

### Requirement: Collider replacement changes only existing authored climbability
The editor SHALL permit only an existing canonical IsClimbable bool replacement on a reviewed
mounted layer instance with a unique direct creator template containing exactly one collider.
All other collider properties, nested shape wire, resources, wrappers, retained peer frames/order,
referenced string bindings and owner/ancestor/creator envelopes SHALL remain frozen. Missing flags,
template/presence/mixed operations and unreviewed owner compositions SHALL refuse.

#### Scenario: Replace an eligible climbability flag
- **WHEN** the instance and creator have reviewed finite primitive or resolved cooked geometry,
  supported positive uniform pose without shear, no AABB adaptation and unit triangle scale
- **THEN** planning permits the existing flag replacement without recomputing bounds or other data
- **AND** reverting that flag alone restores the complete original document bytes

#### Scenario: Dependency or planned frame changes before saving
- **WHEN** a composed or stale save changes planned frames, string bindings, owner/ancestor data,
  the checked creator binding/role/frames or resolved resource bytes/mount configuration
- **THEN** final saving refuses before backup or any output write, for installed and staged targets

#### Scenario: Save with unrelated documents
- **WHEN** all checked dependencies remain exact and the same transaction includes an unrelated
  document or unused appended creator strings
- **THEN** the save may proceed and restoring it returns the exact prior filesystem state
- **AND** success establishes an authored offline flag profile, without claiming live physics,
  general actor construction/removal or compatibility with existing game saves

#### Scenario: Stock collider has absent or unreviewed prerequisites
- **WHEN** an instance lacks IsClimbable or its creator, has an unresolved creator, or its own
  or creator geometry fails the reviewed finite bounds and pose checks
- **THEN** both exact replacement and changed replacement refuse without normalizing any input
- **AND** a corpus inspection refusal does not authorize repair of native cached bounds
