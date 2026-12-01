//! Rust ⇄ C++ bridge to the OCCT shim in `cpp/`.
//!
//! Only plain data and opaque handles cross this boundary — never OCCT types.

#[cxx::bridge(namespace = "oxyde::occt")]
pub(crate) mod bridge {
    struct TopologyCounts {
        solids: u32,
        shells: u32,
        faces: u32,
        edges: u32,
        vertices: u32,
    }

    // ---- Profile input -------------------------------------------------------------------

    struct PlaneData {
        ox: f64,
        oy: f64,
        oz: f64,
        xx: f64,
        xy: f64,
        xz: f64,
        nx: f64,
        ny: f64,
        nz: f64,
    }

    /// A line in space: origin and unit direction.
    struct AxisData {
        ox: f64,
        oy: f64,
        oz: f64,
        dx: f64,
        dy: f64,
        dz: f64,
    }

    enum SegmentKind {
        /// (x0, y0) → (x1, y1)
        Line,
        /// (x0, y0) through (x1, y1) to (x2, y2)
        Arc,
        /// center (x0, y0), radius r
        Circle,
        /// center (x0, y0), one semi-axis to (x1, y1), the other r long
        Ellipse,
        /// (x0, y0) through (x1, y1) to (x2, y2) on the ellipse of center (x3, y3), one
        /// semi-axis to (x4, y4), the other r long
        EllipticArc,
        /// a clamped rational B-spline: `degree`, `poles` as x, y pairs, `weights`, `knots`
        Spline,
    }

    struct SegmentData {
        id: u32,
        kind: SegmentKind,
        x0: f64,
        y0: f64,
        x1: f64,
        y1: f64,
        x2: f64,
        y2: f64,
        x3: f64,
        y3: f64,
        x4: f64,
        y4: f64,
        r: f64,
        degree: u32,
        poles: Vec<f64>,
        weights: Vec<f64>,
        knots: Vec<f64>,
    }

    struct LoopData {
        segments: Vec<SegmentData>,
    }

    /// First loop is the outer boundary, the others are holes.
    struct RegionData {
        loops: Vec<LoopData>,
    }

    /// One section of a loft: a closed contour on its plane.
    struct LoftSectionData {
        plane: PlaneData,
        region: RegionData,
    }

    // ---- Operation results ---------------------------------------------------------------

    enum SourceKind {
        InputFace,
        InputEdge,
        InputVertex,
        OffsetFace,
        ProfileSegment,
        StartCap,
        EndCap,
        /// A face made from a patch (`index` is the patch's).
        Patch,
    }

    /// `input` and `index` are meaningful depending on `kind`
    /// (`index` is the segment id for `ProfileSegment`).
    struct FaceSourceData {
        kind: SourceKind,
        input: u32,
        index: u32,
    }

    struct FaceHistoryData {
        sources: Vec<FaceSourceData>,
    }

    struct OpResultData {
        shape: u64,
        /// One entry per face of the result, in topology order.
        faces: Vec<FaceHistoryData>,
    }

    // ---- Topology ------------------------------------------------------------------------

    enum SurfaceKind {
        Plane,
        Cylinder,
        Cone,
        Sphere,
        Torus,
        BSpline,
        Other,
    }

    enum CurveKind {
        Line,
        Circle,
        Ellipse,
        BSpline,
        Degenerate,
        Other,
    }

    struct FaceData {
        surface: SurfaceKind,
        area: f64,
        cx: f64,
        cy: f64,
        cz: f64,
        has_normal: bool,
        nx: f64,
        ny: f64,
        nz: f64,
        /// Axis of a surface of revolution.
        has_axis: bool,
        axis: AxisData,
        edges: Vec<u32>,
    }

    struct EdgeData {
        curve: CurveKind,
        length: f64,
        mx: f64,
        my: f64,
        mz: f64,
        /// Line of a straight edge, or axis of a circular one.
        has_axis: bool,
        axis: AxisData,
        vertices: Vec<u32>,
        faces: Vec<u32>,
    }

    struct VertexData {
        x: f64,
        y: f64,
        z: f64,
    }

    struct TopologyData {
        faces: Vec<FaceData>,
        edges: Vec<EdgeData>,
        vertices: Vec<VertexData>,
    }

    // ---- Display mesh ----------------------------------------------------------------------

    struct FaceMeshData {
        /// x, y, z per node.
        positions: Vec<f32>,
        /// Three node indices per triangle.
        indices: Vec<u32>,
    }

    struct EdgeLineData {
        /// x, y, z per point.
        points: Vec<f32>,
    }

    struct MeshData {
        faces: Vec<FaceMeshData>,
        edges: Vec<EdgeLineData>,
    }

    /// A point, mm.
    struct PointData {
        x: f64,
        y: f64,
        z: f64,
    }

    /// The shortest distance between two shapes, and where it is on each.
    struct DistanceData {
        distance: f64,
        ax: f64,
        ay: f64,
        az: f64,
        bx: f64,
        by: f64,
        bz: f64,
    }

    /// The point of an edge closest to another point, and the edge's unit tangent there.
    struct EdgeTangentData {
        x: f64,
        y: f64,
        z: f64,
        tx: f64,
        ty: f64,
        tz: f64,
    }

    /// An edge's curve. `kind`: 0 none (an edge without length), 1 a line from `a` to `b`,
    /// 2 a circle or an ellipse (`a` its centre, `x` and `y` its axes, `major` and `minor`
    /// its radii, from angle `start` to `end`), 3 a clamped NURBS (`degree`, `poles` as
    /// x, y, z triples, `weights`, `knots`; `exact` false when approximated).
    struct EdgeCurveData {
        kind: u8,
        exact: bool,
        a: [f64; 3],
        b: [f64; 3],
        x: [f64; 3],
        y: [f64; 3],
        major: f64,
        minor: f64,
        start: f64,
        end: f64,
        degree: u32,
        poles: Vec<f64>,
        weights: Vec<f64>,
        knots: Vec<f64>,
    }

    /// A polyline of a drawing view: (x, y) pairs.
    struct PolylineData {
        points: Vec<f64>,
    }

    /// The edges of shapes seen in a view, visible and hidden.
    struct ProjectionData {
        visible: Vec<PolylineData>,
        hidden: Vec<PolylineData>,
    }

    /// An axis-aligned box.
    struct BoundsData {
        xmin: f64,
        ymin: f64,
        zmin: f64,
        xmax: f64,
        ymax: f64,
        zmax: f64,
    }

    // ---- Volume mesh (Netgen) ---------------------------------------------------------------

    /// Netgen's meshing parameters, as `oxyde_kernel::VolumeMeshOptions` carries them.
    struct VolumeMeshOptionsData {
        max_size: f64,
        min_size: f64,
        grading: f64,
        curvature_safety: f64,
        segments_per_edge: f64,
        second_order: bool,
        optimize_steps: u32,
    }

    /// A volume mesh as Netgen makes it, untouched: node numbering from 0, and Netgen's own
    /// node order and orientation within each element (src/lib.rs converts them).
    struct VolumeMeshData {
        /// x, y, z per node.
        nodes: Vec<f64>,
        /// 4 (first order) or 10 (second order).
        nodes_per_tet: u32,
        /// `nodes_per_tet` node indices per tetrahedron.
        tets: Vec<u32>,
        /// 3 or 6.
        nodes_per_triangle: u32,
        /// `nodes_per_triangle` node indices per boundary triangle.
        triangles: Vec<u32>,
        /// Per boundary triangle, the face it lies on, in topology order.
        triangle_faces: Vec<u32>,
    }

    /// Where a volume mesh is: Netgen's task (empty before it starts) and its percent
    /// within that task.
    struct MeshProgressData {
        task: String,
        percent: f64,
    }

    // ---- STEP colours -----------------------------------------------------------------------

    /// A colour of a solid or a face in a STEP file; `present` false where there is none.
    struct StepColorData {
        present: bool,
        r: u8,
        g: u8,
        b: u8,
        /// 0 = opaque, 1 = invisible.
        transparency: f64,
    }

    /// The colours of one shape: per solid (in `TopExp` order) and per face (indexed like
    /// the shape's topology).
    struct StepShapeColors {
        solids: Vec<StepColorData>,
        faces: Vec<StepColorData>,
    }

    /// The material a STEP file gives a part (its `material name` and `density`
    /// properties, as Fusion 360 and SolidWorks write them per body). `present` false: none.
    struct StepMaterialData {
        present: bool,
        name: String,
        description: String,
        /// kg/m³; 0 when the file gives none.
        density: f64,
    }

    struct StepImportData {
        shape: u64,
        colors: StepShapeColors,
        material: StepMaterialData,
    }

    // ---- STEP assemblies --------------------------------------------------------------------

    struct StepInstanceData {
        /// Index into `StepAssemblyData::nodes`.
        node: u32,
        name: String,
        /// 3 × 4 rigid motion, row-major.
        rows: Vec<f64>,
    }

    struct StepNodeData {
        name: String,
        is_assembly: bool,
        /// A part's solids as a STEP file; empty when it has none.
        step: Vec<u8>,
        /// What the file says the part is made of.
        material: StepMaterialData,
        instances: Vec<StepInstanceData>,
    }

    struct StepAssemblyData {
        nodes: Vec<StepNodeData>,
        root: u32,
    }

    unsafe extern "C++" {
        include!("oxyde-occt/cpp/shim.h");

        /// A kernel for one thread. Shapes live in an arena shared by every session of the
        /// process, so a handle is valid in any of them.
        type Session;

        fn new_session() -> UniquePtr<Session>;

        /// Version of the OCCT headers the shim was compiled against, e.g. "7.8.1".
        fn occt_version() -> String;

        fn make_box(
            self: Pin<&mut Session>,
            x: f64,
            y: f64,
            z: f64,
            dx: f64,
            dy: f64,
            dz: f64,
        ) -> Result<u64>;

        fn extrude(
            self: Pin<&mut Session>,
            plane: &PlaneData,
            regions: &[RegionData],
            dx: f64,
            dy: f64,
            dz: f64,
        ) -> Result<OpResultData>;

        /// Lofts a solid through closed contours, smoothly or `ruled` (straight between
        /// sections).
        fn loft(
            self: Pin<&mut Session>,
            sections: &[LoftSectionData],
            ruled: bool,
        ) -> Result<OpResultData>;

        /// Revolves by `angle` radians about `axis` (right-hand rule).
        fn revolve(
            self: Pin<&mut Session>,
            plane: &PlaneData,
            regions: &[RegionData],
            axis: &AxisData,
            angle: f64,
        ) -> Result<OpResultData>;

        /// Sweeps the profile along `path`: connected segments on `path_plane`, in order.
        fn sweep(
            self: Pin<&mut Session>,
            plane: &PlaneData,
            regions: &[RegionData],
            path_plane: &PlaneData,
            path: &[SegmentData],
        ) -> Result<OpResultData>;

        /// Thick solid: removes `faces`, offsets the rest by `offset` (negative = inward).
        fn shell(
            self: Pin<&mut Session>,
            shape: u64,
            faces: &[u32],
            offset: f64,
        ) -> Result<OpResultData>;

        /// Copy moved by the 3 × 4 matrix `rows` (row-major), which may be a mirror.
        fn transform(self: Pin<&mut Session>, shape: u64, rows: &[f64]) -> Result<OpResultData>;

        /// The shape in OCCT's binary BRep format, without meshes.
        fn write_brep(self: Pin<&mut Session>, shape: u64) -> Result<Vec<u8>>;

        /// A shape read from OCCT's binary BRep format.
        fn read_brep(self: Pin<&mut Session>, bytes: &[u8]) -> Result<u64>;

        /// A solid from a closed triangle mesh, `points` x y z after one another,
        /// `triangles` three indices each.
        fn solid_from_mesh(
            self: Pin<&mut Session>,
            points: &[f64],
            triangles: &[u32],
        ) -> Result<OpResultData>;

        /// A solid from bicubic Bézier patches sewn together: 48 numbers a patch, its 16
        /// control points x y z, the `j`-th along v after one another for each `i` along u.
        fn solid_from_patches(self: Pin<&mut Session>, poles: &[f64]) -> Result<OpResultData>;

        /// `kind`: 0 = fuse, 1 = cut, 2 = common; all `tools` at once.
        fn boolean_op(
            self: Pin<&mut Session>,
            kind: u8,
            target: u64,
            tools: &[u64],
        ) -> Result<OpResultData>;

        fn fillet(
            self: Pin<&mut Session>,
            shape: u64,
            edges: &[u32],
            radius: f64,
        ) -> Result<OpResultData>;

        fn chamfer(
            self: Pin<&mut Session>,
            shape: u64,
            edges: &[u32],
            distance: f64,
        ) -> Result<OpResultData>;

        /// `first` along `faces[i]` from `edges[i]`; `second` a distance (kind 0) or an
        /// angle in radians (kind 1).
        fn chamfer_with(
            self: Pin<&mut Session>,
            shape: u64,
            edges: &[u32],
            faces: &[u32],
            first: f64,
            kind: u8,
            second: f64,
        ) -> Result<OpResultData>;

        fn release(self: Pin<&mut Session>, shape: u64);

        fn topology(self: &Session, shape: u64) -> Result<TopologyData>;

        fn tessellate(self: &Session, shape: u64, deflection: f64) -> Result<MeshData>;

        /// A fresh mesh with both a linear and an angular deflection (radians), for
        /// export; a triangulation made earlier is thrown away first.
        fn tessellate_with(
            self: &Session,
            shape: u64,
            deflection: f64,
            angle: f64,
        ) -> Result<MeshData>;

        fn volume(self: &Session, shape: u64) -> Result<f64>;

        fn centre_of_mass(self: &Session, shape: u64) -> Result<PointData>;

        fn bounds(self: &Session, shape: u64) -> Result<BoundsData>;

        /// The shortest distance between part of `a` and part of `b`: the whole shape
        /// (kind 0), or a face (1), an edge (2) or a vertex (3) by index in its topology.
        fn distance(
            self: &Session,
            a: u64,
            a_kind: u8,
            a_index: u32,
            b: u64,
            b_kind: u8,
            b_index: u32,
        ) -> Result<DistanceData>;

        /// The point of edge `edge` of `shape` (by index in its topology) closest to
        /// (`x`, `y`, `z`), and the edge's unit tangent there, along its curve.
        fn edge_tangent(
            self: &Session,
            shape: u64,
            edge: u32,
            x: f64,
            y: f64,
            z: f64,
        ) -> Result<EdgeTangentData>;

        /// The curve of edge `edge` of `shape` (by index in its topology), as far as the edge
        /// reaches.
        fn edge_curve(self: &Session, shape: u64, edge: u32) -> Result<EdgeCurveData>;

        /// The edges of `shapes` seen along -normal of `view` (orthographic, hidden line
        /// removal), in the view's frame, each polyline within `deflection` mm.
        fn project_edges(
            self: &Session,
            shapes: &[u64],
            view: &PlaneData,
            deflection: f64,
        ) -> Result<ProjectionData>;

        fn topology_counts(self: &Session, shape: u64) -> Result<TopologyCounts>;

        /// Whether the shim was built with Netgen.
        fn has_netgen() -> bool;

        /// Version of the Netgen the shim was built with, or "" without one.
        fn netgen_version() -> String;

        /// A volume mesh's progress and request to stop; thread-safe.
        type MeshMonitor;

        fn new_mesh_monitor() -> Result<UniquePtr<MeshMonitor>>;

        /// Asks the mesh `monitor` was given to stop at Netgen's next check.
        fn request_stop(self: &MeshMonitor);

        fn progress(self: &MeshMonitor) -> Result<MeshProgressData>;

        /// Fills the one solid of `shape` with tetrahedra (Netgen, one call at a time),
        /// reporting to `monitor` while it runs; fails once `monitor` is asked to stop.
        fn volume_mesh(
            self: &Session,
            shape: u64,
            options: &VolumeMeshOptionsData,
            monitor: &MeshMonitor,
        ) -> Result<VolumeMeshData>;

        /// Writes the shapes with their colours (`colors` indexed like `shapes`, or empty)
        /// and materials (`materials` indexed like `shapes`, or empty).
        fn export_step(
            self: &Session,
            shapes: &[u64],
            colors: &[StepShapeColors],
            materials: &[StepMaterialData],
            path: &str,
        ) -> Result<()>;

        /// Writes the shapes to an IGES file, in millimetres.
        fn export_iges(self: &Session, shapes: &[u64], path: &str) -> Result<()>;

        /// Reads the solids of a STEP file held in memory, in millimetres, with their
        /// colours.
        fn import_step(self: Pin<&mut Session>, data: &[u8]) -> Result<StepImportData>;

        /// Reads the product structure of a STEP file held in memory: every part once, as
        /// its own STEP file, and every assembly with its placed instances. Children come
        /// before their parents.
        fn read_step_assembly(self: Pin<&mut Session>, data: &[u8]) -> Result<StepAssemblyData>;
    }
}

pub(crate) use bridge::*;

// SAFETY: a `MeshMonitor` is an atomic flag and a mutex-guarded copy of Netgen's progress
// (cpp/netgen_mesh.h); every method may be called from any thread.
unsafe impl Send for MeshMonitor {}
unsafe impl Sync for MeshMonitor {}
