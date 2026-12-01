#include "oxyde-occt/cpp/shim.h"
#include "oxyde-occt/src/ffi.rs.h"

#include <BRepAdaptor_Curve.hxx>
#include <BRepAdaptor_Surface.hxx>
#include <Bnd_Box.hxx>
#include <BRepAlgoAPI_BooleanOperation.hxx>
#include <BRepAlgoAPI_Common.hxx>
#include <BRepAlgoAPI_Cut.hxx>
#include <BRepAlgoAPI_Fuse.hxx>
#include <BRepBndLib.hxx>
#include <BRepBuilderAPI_MakeEdge.hxx>
#include <BRepBuilderAPI_MakeFace.hxx>
#include <BRepBuilderAPI_MakeShape.hxx>
#include <BRepBuilderAPI_MakeShapeOnMesh.hxx>
#include <limits>
#include <BRepBuilderAPI_MakeVertex.hxx>
#include <BRepExtrema_DistShapeShape.hxx>
#include <BRepBuilderAPI_MakeWire.hxx>
#include <BRepBuilderAPI_Transform.hxx>
#include <BRepCheck_Analyzer.hxx>
#include <BRepFilletAPI_MakeChamfer.hxx>
#include <BRepFilletAPI_LocalOperation.hxx>
#include <BRepFilletAPI_MakeFillet.hxx>
#include <BRepGProp.hxx>
#include <BRepMesh_IncrementalMesh.hxx>
#include <BRepOffsetAPI_MakeOffsetShape.hxx>
#include <BRepOffsetAPI_MakePipe.hxx>
#include <BRepOffsetAPI_MakeThickSolid.hxx>
#include <BRepOffsetAPI_ThruSections.hxx>
#include <BRepOffset_Mode.hxx>
#include <BRepPrimAPI_MakeBox.hxx>
#include <BRepPrimAPI_MakePrism.hxx>
#include <BRepPrimAPI_MakeRevol.hxx>
#include <BRepLib.hxx>
#include <BRepTools.hxx>
#include <HLRAlgo_Projector.hxx>
#include <HLRBRep_Algo.hxx>
#include <HLRBRep_HLRToShape.hxx>
#include <BRep_Builder.hxx>
#include <BRep_Tool.hxx>
#include <ElCLib.hxx>
#include <GC_MakeArcOfCircle.hxx>
#include <GC_MakeArcOfEllipse.hxx>
#include <GCPnts_TangentialDeflection.hxx>
#include <GProp_GProps.hxx>
#include <GeomAbs_CurveType.hxx>
#include <GeomAbs_JoinType.hxx>
#include <GeomAbs_SurfaceType.hxx>
#include <GeomFill_Trihedron.hxx>
#include <GeomConvert.hxx>
#include <GeomConvert_ApproxCurve.hxx>
#include <Geom_BSplineCurve.hxx>
#include <Geom_BezierCurve.hxx>
#include <Geom_BezierSurface.hxx>
#include <Geom_Curve.hxx>
#include <Geom_Hyperbola.hxx>
#include <Geom_Parabola.hxx>
#include <Geom_TrimmedCurve.hxx>
#include <IFSelect_ReturnStatus.hxx>
#include <IGESControl_Controller.hxx>
#include <IGESControl_Writer.hxx>
#include <Interface_Static.hxx>
#include <Poly_Triangle.hxx>
#include <Poly_Triangulation.hxx>
#include <Precision.hxx>
#include <STEPControl_Reader.hxx>
#include <STEPControl_Writer.hxx>
#include <STEPCAFControl_Reader.hxx>
#include <STEPCAFControl_Writer.hxx>
#include <Quantity_Color.hxx>
#include <Quantity_ColorRGBA.hxx>
#include <ShapeUpgrade_UnifySameDomain.hxx>
#include <TopLoc_Location.hxx>
#include <TopTools_DataMapOfShapeShape.hxx>
#include <XCAFDoc_ColorTool.hxx>
#include <XCAFDoc_ColorType.hxx>
#include <TCollection_AsciiString.hxx>
#include <TCollection_ExtendedString.hxx>
#include <TCollection_HAsciiString.hxx>
#include <TDataStd_TreeNode.hxx>
#include <XCAFDoc.hxx>
#include <XCAFDoc_MaterialTool.hxx>
#include <TDF_Label.hxx>
#include <TDF_LabelSequence.hxx>
#include <TDF_Tool.hxx>
#include <TDataStd_Name.hxx>
#include <TDocStd_Document.hxx>
#include <XCAFApp_Application.hxx>
#include <XCAFDoc_DocumentTool.hxx>
#include <XCAFDoc_ShapeTool.hxx>
#include <BRepBuilderAPI_MakeSolid.hxx>
#include <BRepBuilderAPI_Sewing.hxx>
#include <ShapeFix_Shape.hxx>
#include <TopoDS_Shell.hxx>
#include <sstream>
#include <Standard_Failure.hxx>
#include <Standard_Version.hxx>
#include <TopAbs_ShapeEnum.hxx>
#include <TopLoc_Location.hxx>
#include <TopExp.hxx>
#include <TopExp_Explorer.hxx>
#include <TopTools_IndexedDataMapOfShapeListOfShape.hxx>
#include <TopTools_IndexedMapOfShape.hxx>
#include <TopTools_ListOfShape.hxx>
#include <TColStd_Array1OfInteger.hxx>
#include <TColStd_Array1OfReal.hxx>
#include <TColgp_Array1OfPnt.hxx>
#include <TColgp_Array2OfPnt.hxx>
#include <BinTools.hxx>
#include <TopoDS.hxx>
#include <TopoDS_Compound.hxx>
#include <TopoDS_Edge.hxx>
#include <TopoDS_Face.hxx>
#include <TopoDS_Vertex.hxx>
#include <TopoDS_Wire.hxx>
#include <gp_Ax1.hxx>
#include <gp_Ax2.hxx>
#include <gp_Ax3.hxx>
#include <gp_Circ.hxx>
#include <gp_Cone.hxx>
#include <gp_Cylinder.hxx>
#include <gp_Dir.hxx>
#include <gp_Elips.hxx>
#include <gp_Lin.hxx>
#include <gp_Pln.hxx>
#include <gp_Pnt.hxx>
#include <gp_Sphere.hxx>
#include <gp_Torus.hxx>
#include <gp_Trsf.hxx>
#include <gp_Vec.hxx>

#include <algorithm>
#include <cmath>
#include <initializer_list>
#include <stdexcept>
#include <functional>
#include <map>
#include <mutex>
#include <string>
#include <unordered_map>
#include <utility>
#include <vector>

namespace oxyde::occt {

namespace {

// "Standard_Failure: what went wrong", as OCCT tells it.
std::string failure_text(const Standard_Failure& e) {
#if OCC_VERSION_HEX >= 0x080000
    // OCCT 8: exceptions derive from std::exception and are no longer Standard_Transient.
    std::string message = e.ExceptionType();
    const char* detail = e.what();
#else
    std::string message = e.DynamicType()->Name();
    const char* detail = e.GetMessageString();
#endif
    if (detail != nullptr && *detail != '\0') {
        message += ": ";
        message += detail;
    }
    return message;
}

// Runs `body`, converting every exception into std::runtime_error prefixed with `op`.
// Before OCCT 8, Standard_Failure did not derive from std::exception, so cxx would not catch it.
template <typename F>
auto guarded(const char* op, F&& body) -> decltype(body()) {
    try {
        return body();
    } catch (const Standard_Failure& e) {
        throw std::runtime_error(std::string(op) + ": " + failure_text(e));
    } catch (const std::exception& e) {
        throw std::runtime_error(std::string(op) + ": " + e.what());
    } catch (...) {
        throw std::runtime_error(std::string(op) + ": unknown C++ exception");
    }
}

std::uint32_t count_subshapes(const TopoDS_Shape& shape, TopAbs_ShapeEnum kind) {
    TopTools_IndexedMapOfShape map;
    TopExp::MapShapes(shape, kind, map);
    return static_cast<std::uint32_t>(map.Extent());
}

// ---- STEP import helpers -------------------------------------------------------------------

// OCCT's STEP translators and the XCAF application keep global state: two sessions reading
// or writing STEP at the same time can crash. Every STEP read and write holds this lock.
std::mutex& step_mutex() {
    static std::mutex mutex;
    return mutex;
}

// The solids of `all` as one shape (a compound when there are several), repaired and
// facing outward. Sewn surfaces count when they close a volume. Null when there is none.
// `origin`, when given, maps every solid and face the repair replaced to the shape it came
// from, so that colours can still be looked up on the original.
TopoDS_Shape solid_body(const TopoDS_Shape& all, TopTools_DataMapOfShapeShape* origin = nullptr) {
    TopTools_IndexedMapOfShape solids;
    TopExp::MapShapes(all, TopAbs_SOLID, solids);
    if (solids.Extent() == 0) {
        // Surfaces only: sew them, and keep the closed shells as solids.
        BRepBuilderAPI_Sewing sewing(1.0e-3);
        sewing.Add(all);
        sewing.Perform();
        TopTools_IndexedMapOfShape shells;
        TopExp::MapShapes(sewing.SewedShape(), TopAbs_SHELL, shells);
        for (int i = 1; i <= shells.Extent(); ++i) {
            const TopoDS_Shell& shell = TopoDS::Shell(shells(i));
            if (BRep_Tool::IsClosed(shell)) {
                BRepBuilderAPI_MakeSolid solid(shell);
                if (solid.IsDone()) {
                    solids.Add(solid.Solid());
                }
            }
        }
    }
    if (solids.Extent() == 0) {
        return TopoDS_Shape();
    }

    // Repaired one by one, and turned the right way out: some exporters write solids
    // inside out, and one such solid among others must not go unnoticed.
    TopTools_IndexedMapOfShape repaired;
    for (int i = 1; i <= solids.Extent(); ++i) {
        ShapeFix_Shape fix(solids(i));
        fix.Perform();
        const TopoDS_Shape fixed = fix.Shape();
        if (origin != nullptr) {
            TopTools_IndexedMapOfShape fixed_solids;
            TopExp::MapShapes(fixed, TopAbs_SOLID, fixed_solids);
            for (int j = 1; j <= fixed_solids.Extent(); ++j) {
                if (!fixed_solids(j).IsSame(solids(i))) {
                    origin->Bind(fixed_solids(j), solids(i));
                }
            }
            TopTools_IndexedMapOfShape faces;
            TopExp::MapShapes(solids(i), TopAbs_FACE, faces);
            for (int j = 1; j <= faces.Extent(); ++j) {
                const TopoDS_Shape replaced = fix.Context()->Apply(faces(j));
                if (!replaced.IsNull() && replaced.ShapeType() == TopAbs_FACE &&
                    !replaced.IsSame(faces(j))) {
                    origin->Bind(replaced, faces(j));
                }
            }
        }
        TopExp::MapShapes(fixed, TopAbs_SOLID, repaired);
    }
    std::vector<TopoDS_Shape> body;
    for (int i = 1; i <= repaired.Extent(); ++i) {
        TopoDS_Shape solid = repaired(i);
        GProp_GProps props;
        BRepGProp::VolumeProperties(solid, props);
        if (props.Mass() < 0.0) {
            solid.Reverse();
        }
        body.push_back(solid);
    }
    if (body.empty()) {
        return TopoDS_Shape();
    }
    if (body.size() == 1) {
        return body[0];
    }
    TopoDS_Compound compound;
    BRep_Builder builder;
    builder.MakeCompound(compound);
    for (const TopoDS_Shape& solid : body) {
        builder.Add(compound, solid);
    }
    return compound;
}

// ---- STEP colours --------------------------------------------------------------------------
//
// STEP carries a colour (and since AP242, a transparency) per solid and per face, which
// OCCT's XDE layer keeps in an XCAF document: a label per shape, sub-shape labels for the
// faces that have a colour of their own, and the colours as attributes on them. Files are
// written and read through such a document, so colours travel with the geometry.

// An XCAF document that is closed however the scope ends.
class XcafDocument {
public:
    XcafDocument() : app_(XCAFApp_Application::GetApplication()) {
        app_->NewDocument("MDTV-XCAF", doc_);
    }
    ~XcafDocument() {
        try {
            if (!doc_.IsNull() && doc_->IsOpened()) {
                app_->Close(doc_);
            }
        } catch (...) {
        }
    }
    XcafDocument(const XcafDocument&) = delete;
    XcafDocument& operator=(const XcafDocument&) = delete;

    const Handle(TDocStd_Document)& handle() const { return doc_; }
    Handle(XCAFDoc_ShapeTool) shapes() const {
        return XCAFDoc_DocumentTool::ShapeTool(doc_->Main());
    }
    Handle(XCAFDoc_ColorTool) colors() const {
        return XCAFDoc_DocumentTool::ColorTool(doc_->Main());
    }
    Handle(XCAFDoc_MaterialTool) materials() const {
        return XCAFDoc_DocumentTool::MaterialTool(doc_->Main());
    }

private:
    Handle(XCAFApp_Application) app_;
    Handle(TDocStd_Document) doc_;
};

// STEP stores sRGB values; OCCT's Quantity_Color holds linear RGB and converts on request.
StepColorData color_data(const Quantity_ColorRGBA& color) {
    double r = 0.0;
    double g = 0.0;
    double b = 0.0;
    color.GetRGB().Values(r, g, b, Quantity_TOC_sRGB);
    const auto channel = [](double v) {
        return static_cast<std::uint8_t>(std::lround(std::min(std::max(v, 0.0), 1.0) * 255.0));
    };
    StepColorData out{};
    out.present = true;
    out.r = channel(r);
    out.g = channel(g);
    out.b = channel(b);
    const double alpha = std::min(std::max(static_cast<double>(color.Alpha()), 0.0), 1.0);
    out.transparency = 1.0 - alpha;
    return out;
}

Quantity_ColorRGBA rgba_of(const StepColorData& data) {
    const Quantity_Color rgb(data.r / 255.0, data.g / 255.0, data.b / 255.0, Quantity_TOC_sRGB);
    const double transparency = std::min(std::max(data.transparency, 0.0), 1.0);
    return Quantity_ColorRGBA(rgb, static_cast<float>(1.0 - transparency));
}

// The colour an XCAF document gives `shape` (a solid or a face): its surface colour, else
// its general one; looked up as the shape is, then without its location (a face of a
// placed part is registered unplaced).
bool xcaf_color(const Handle(XCAFDoc_ColorTool)& tool, const TopoDS_Shape& shape,
                Quantity_ColorRGBA& out) {
    if (tool->GetColor(shape, XCAFDoc_ColorSurf, out) ||
        tool->GetColor(shape, XCAFDoc_ColorGen, out)) {
        return true;
    }
    if (!shape.Location().IsIdentity()) {
        const TopoDS_Shape bare = shape.Located(TopLoc_Location());
        return tool->GetColor(bare, XCAFDoc_ColorSurf, out) ||
               tool->GetColor(bare, XCAFDoc_ColorGen, out);
    }
    return false;
}

// The colours of the solids and faces of `body` as `tool` holds them (`origin` maps
// repaired sub-shapes to the shapes the file had). Faces without a colour of their own
// take their solid's, so every face ends up with the colour it is shown in.
StepShapeColors colors_of(const TopoDS_Shape& body, const Handle(XCAFDoc_ColorTool)& tool,
                          const TopTools_DataMapOfShapeShape& origin) {
    const auto lookup = [&](const TopoDS_Shape& sub) {
        const TopoDS_Shape& original = origin.IsBound(sub) ? origin.Find(sub) : sub;
        Quantity_ColorRGBA color;
        StepColorData data{};
        if (xcaf_color(tool, original, color)) {
            data = color_data(color);
        }
        return data;
    };
    StepShapeColors out{};
    TopTools_IndexedMapOfShape solids;
    TopExp::MapShapes(body, TopAbs_SOLID, solids);
    for (int i = 1; i <= solids.Extent(); ++i) {
        out.solids.push_back(lookup(solids(i)));
    }
    TopTools_IndexedMapOfShape faces;
    TopExp::MapShapes(body, TopAbs_FACE, faces);
    for (int i = 1; i <= faces.Extent(); ++i) {
        out.faces.push_back(lookup(faces(i)));
    }
    for (int i = 1; i <= solids.Extent(); ++i) {
        const StepColorData& solid = out.solids[static_cast<std::size_t>(i - 1)];
        if (!solid.present) {
            continue;
        }
        for (TopExp_Explorer it(solids(i), TopAbs_FACE); it.More(); it.Next()) {
            const int k = faces.FindIndex(it.Current());
            if (k >= 1 && !out.faces[static_cast<std::size_t>(k - 1)].present) {
                out.faces[static_cast<std::size_t>(k - 1)] = solid;
            }
        }
    }
    return out;
}

// Gives the colour of a solid or a face of shape number `shape`; false when it has none.
using ColorOf =
    std::function<bool(std::size_t shape, const TopoDS_Shape& sub, Quantity_ColorRGBA& out)>;

// A material without a name: what shapes get when the file names none.
StepMaterialData no_material() {
    StepMaterialData out{};
    out.present = false;
    out.density = 0.0;
    return out;
}

// The material XCAF attached to a shape label when the STEP file was read with materials
// on: the `material name` property and the `density` measure (Fusion 360 and SolidWorks
// write them for every body). The density comes back as the reader converted it; the Rust
// side settles its unit.
StepMaterialData material_of(const TDF_Label& label) {
    StepMaterialData out = no_material();
    if (label.IsNull()) {
        return out;
    }
    Handle(TDataStd_TreeNode) node;
    if (!label.FindAttribute(XCAFDoc::MaterialRefGUID(), node) || !node->HasFather()) {
        return out;
    }
    Handle(TCollection_HAsciiString) name, description, density_name, density_type;
    double density = 0.0;
    if (!XCAFDoc_MaterialTool::GetMaterial(node->Father()->Label(), name, description, density,
                                           density_name, density_type)) {
        return out;
    }
    if (name.IsNull() || name->IsEmpty()) {
        return out;
    }
    out.present = true;
    out.name = rust::String::lossy(name->ToCString());
    out.description =
        description.IsNull() ? rust::String() : rust::String::lossy(description->ToCString());
    out.density = (std::isfinite(density) && density > 0.0) ? density : 0.0;
    return out;
}

// Puts `shapes` into a fresh XCAF document (one product each), colours their solids and
// faces as `color_of` says, gives each the material `materials` names for it (indexed like
// `shapes`, or empty), and hands the document to `use` (which writes it).
void with_colored_document(const std::vector<TopoDS_Shape>& shapes, const ColorOf& color_of,
                           const std::vector<StepMaterialData>& materials,
                           const std::function<void(const Handle(TDocStd_Document)&)>& use) {
    XcafDocument doc;
    const Handle(XCAFDoc_ShapeTool) shape_tool = doc.shapes();
    const Handle(XCAFDoc_ColorTool) color_tool = doc.colors();
    for (std::size_t i = 0; i < shapes.size(); ++i) {
        const TopoDS_Shape& shape = shapes[i];
        const TDF_Label label = shape_tool->AddShape(shape, false);
        if (label.IsNull()) {
            throw std::runtime_error("shape " + std::to_string(i) + " could not be registered");
        }
        if (i < materials.size() && materials[i].present) {
            const StepMaterialData& m = materials[i];
            const std::string name(m.name);
            const std::string description(m.description);
            // Written as Fusion 360 does: a `density measure` in kilograms per cubic metre.
            doc.materials()->SetMaterial(
                label, new TCollection_HAsciiString(name.c_str()),
                new TCollection_HAsciiString(description.c_str()), m.density,
                new TCollection_HAsciiString("density measure"),
                new TCollection_HAsciiString("POSITIVE_RATIO_MEASURE"));
        }
        Quantity_ColorRGBA color;
        for (TopExp_Explorer it(shape, TopAbs_SOLID); it.More(); it.Next()) {
            if (!color_of(i, it.Current(), color)) {
                continue;
            }
            const TDF_Label target = it.Current().IsSame(shape)
                                         ? label
                                         : shape_tool->AddSubShape(label, it.Current());
            if (!target.IsNull()) {
                color_tool->SetColor(target, color, XCAFDoc_ColorSurf);
            }
        }
        for (TopExp_Explorer it(shape, TopAbs_FACE); it.More(); it.Next()) {
            if (!color_of(i, it.Current(), color)) {
                continue;
            }
            const TDF_Label target = shape_tool->AddSubShape(label, it.Current());
            if (!target.IsNull()) {
                color_tool->SetColor(target, color, XCAFDoc_ColorSurf);
            }
        }
    }
    use(doc.handle());
}

// `shape` written as a STEP file, in millimetres, with the colours `color_of` gives its
// solids and faces and the material `material` names.
rust::Vec<std::uint8_t> step_bytes(const TopoDS_Shape& shape, const ColorOf& color_of,
                                   const StepMaterialData& material) {
    std::ostringstream stream;
    with_colored_document({shape}, color_of, {material}, [&](const Handle(TDocStd_Document)& doc) {
        STEPCAFControl_Writer writer;
        writer.SetColorMode(true);
        writer.SetMaterialMode(true);
        if (!writer.Transfer(doc, STEPControl_AsIs)) {
            throw std::runtime_error("transfer of a part failed");
        }
        if (writer.WriteStream(stream) != IFSelect_RetDone) {
            throw std::runtime_error("could not write a part");
        }
    });
    const std::string text = stream.str();
    rust::Vec<std::uint8_t> out;
    out.reserve(text.size());
    for (const char c : text) {
        out.push_back(static_cast<std::uint8_t>(c));
    }
    return out;
}

// The name attribute of an XCAF label, in UTF-8; empty when it has none.
std::string label_name(const TDF_Label& label) {
    Handle(TDataStd_Name) name;
    if (!label.FindAttribute(TDataStd_Name::GetID(), name)) {
        return std::string();
    }
    const TCollection_ExtendedString& text = name->Get();
    std::string out(static_cast<std::size_t>(text.LengthOfCString()) + 1, '\0');
    Standard_PCharacter buffer = &out[0];
    const int length = text.ToUTF8CString(buffer);
    out.resize(static_cast<std::size_t>(std::max(length, 0)));
    // OCCT names unnamed instances after the label they refer to: "=>[0:1:1:4]".
    if (out.rfind("=>[", 0) == 0) {
        return std::string();
    }
    return out;
}

StepInstanceData instance_data(std::uint32_t node, const std::string& name, const gp_Trsf& trsf) {
    StepInstanceData out{};
    out.node = node;
    out.name = rust::String(name);
    for (int row = 1; row <= 3; ++row) {
        for (int col = 1; col <= 4; ++col) {
            out.rows.push_back(trsf.Value(row, col));
        }
    }
    return out;
}

// Walks an XCAF document, adding each part and assembly to `out` once, children first.
class StepTreeBuilder {
public:
    StepTreeBuilder(StepAssemblyData& out, Handle(XCAFDoc_ColorTool) colors)
        : out_(out), colors_(std::move(colors)) {}

    // Index of the node for a shape definition label.
    std::uint32_t node(const TDF_Label& label) {
        TCollection_AsciiString entry;
        TDF_Tool::Entry(label, entry);
        const std::string key(entry.ToCString());
        const auto found = done_.find(key);
        if (found != done_.end()) {
            return found->second;
        }
        std::uint32_t index;
        if (XCAFDoc_ShapeTool::IsAssembly(label)) {
            StepNodeData node{};
            node.name = rust::String(label_name(label));
            node.is_assembly = true;
            TDF_LabelSequence components;
            XCAFDoc_ShapeTool::GetComponents(label, components, false);
            for (int i = 1; i <= components.Length(); ++i) {
                const TDF_Label& component = components.Value(i);
                TDF_Label referred;
                if (!XCAFDoc_ShapeTool::GetReferredShape(component, referred)) {
                    continue;
                }
                const gp_Trsf trsf = XCAFDoc_ShapeTool::GetLocation(component).Transformation();
                const bool rigid = !trsf.IsNegative() && std::abs(trsf.ScaleFactor() - 1.0) < 1e-9;
                if (rigid) {
                    const std::uint32_t child = this->node(referred);
                    node.instances.push_back(instance_data(child, label_name(component), trsf));
                } else {
                    // Mirrored or scaled: a part of its own, with the motion applied.
                    const TopoDS_Shape moved =
                        BRepBuilderAPI_Transform(XCAFDoc_ShapeTool::GetShape(referred), trsf, true)
                            .Shape();
                    const std::uint32_t child = part(label_name(referred) + " (mirrored)",
                                                     moved, material_of(referred));
                    node.instances.push_back(instance_data(child, label_name(component), gp_Trsf()));
                }
            }
            index = static_cast<std::uint32_t>(out_.nodes.size());
            out_.nodes.push_back(std::move(node));
        } else {
            index = part(label_name(label), XCAFDoc_ShapeTool::GetShape(label),
                         material_of(label));
        }
        done_.emplace(key, index);
        return index;
    }

private:
    std::uint32_t part(const std::string& name, const TopoDS_Shape& shape,
                       const StepMaterialData& material) {
        StepNodeData node{};
        node.name = rust::String(name);
        node.is_assembly = false;
        node.material = material;
        if (!shape.IsNull()) {
            TopTools_DataMapOfShapeShape origin;
            const TopoDS_Shape body = solid_body(shape, &origin);
            if (!body.IsNull()) {
                // The part's own colours go with it: looked up on the shapes the file
                // had, for the faces the repair replaced.
                const ColorOf color_of = [&](std::size_t, const TopoDS_Shape& sub,
                                             Quantity_ColorRGBA& out) {
                    const TopoDS_Shape& original = origin.IsBound(sub) ? origin.Find(sub) : sub;
                    return xcaf_color(colors_, original, out);
                };
                node.step = step_bytes(body, color_of, material);
            }
        }
        out_.nodes.push_back(std::move(node));
        return static_cast<std::uint32_t>(out_.nodes.size() - 1);
    }

    StepAssemblyData& out_;
    Handle(XCAFDoc_ColorTool) colors_;
    std::map<std::string, std::uint32_t> done_;
};

// ---- History helpers -----------------------------------------------------------------------

OpResultData empty_result(const TopTools_IndexedMapOfShape& result_faces) {
    OpResultData out{};
    for (int i = 1; i <= result_faces.Extent(); ++i) {
        out.faces.push_back(FaceHistoryData{});
    }
    return out;
}

// Records `kind/input/index` as a source of `face`, if `face` is a face of the result.
void add_source(OpResultData& out, const TopTools_IndexedMapOfShape& result_faces,
                const TopoDS_Shape& face, SourceKind kind, std::uint32_t input,
                std::uint32_t index) {
    if (face.IsNull() || face.ShapeType() != TopAbs_FACE) {
        return;
    }
    const int position = result_faces.FindIndex(face);
    if (position <= 0) {
        return;
    }
    FaceHistoryData& entry = out.faces[static_cast<std::size_t>(position - 1)];
    for (const FaceSourceData& existing : entry.sources) {
        if (existing.kind == kind && existing.input == input && existing.index == index) {
            return;
        }
    }
    FaceSourceData source{};
    source.kind = kind;
    source.input = input;
    source.index = index;
    entry.sources.push_back(source);
}

void add_sources(OpResultData& out, const TopTools_IndexedMapOfShape& result_faces,
                 const TopTools_ListOfShape& faces, SourceKind kind, std::uint32_t input,
                 std::uint32_t index) {
    for (TopTools_ListOfShape::Iterator it(faces); it.More(); it.Next()) {
        add_source(out, result_faces, it.Value(), kind, input, index);
    }
}

// Faces of `input` that survive into the result, unchanged or modified.
void record_kept_faces(BRepBuilderAPI_MakeShape& algo, const TopoDS_Shape& input,
                       std::uint32_t input_index,
                       const TopTools_IndexedMapOfShape& result_faces, OpResultData& out) {
    TopTools_IndexedMapOfShape faces;
    TopExp::MapShapes(input, TopAbs_FACE, faces);
    for (int j = 1; j <= faces.Extent(); ++j) {
        const TopoDS_Shape& face = faces(j);
        const auto index = static_cast<std::uint32_t>(j - 1);
        if (algo.IsDeleted(face)) {
            continue;
        }
        const TopTools_ListOfShape& modified = algo.Modified(face);
        if (modified.IsEmpty()) {
            add_source(out, result_faces, face, SourceKind::InputFace, input_index, index);
        } else {
            add_sources(out, result_faces, modified, SourceKind::InputFace, input_index, index);
        }
    }
}

// Faces generated from sub-shapes of type `type` of `input` (fillet faces from edges, ...).
void record_generated_faces(BRepBuilderAPI_MakeShape& algo, const TopoDS_Shape& input,
                            std::uint32_t input_index, TopAbs_ShapeEnum type,
                            SourceKind kind, const TopTools_IndexedMapOfShape& result_faces,
                            OpResultData& out) {
    TopTools_IndexedMapOfShape subshapes;
    TopExp::MapShapes(input, type, subshapes);
    for (int j = 1; j <= subshapes.Extent(); ++j) {
        add_sources(out, result_faces, algo.Generated(subshapes(j)), kind, input_index,
                    static_cast<std::uint32_t>(j - 1));
    }
}

// ---- Profile construction ------------------------------------------------------------------

struct Frame {
    gp_Ax3 axes;
    gp_Pnt origin;
    gp_Vec x;
    gp_Vec y;

    explicit Frame(const PlaneData& p)
        : axes(gp_Pnt(p.ox, p.oy, p.oz), gp_Dir(p.nx, p.ny, p.nz), gp_Dir(p.xx, p.xy, p.xz)),
          origin(axes.Location()), x(axes.XDirection()), y(axes.YDirection()) {}

    gp_Pnt at(double u, double v) const { return origin.Translated(x * u + y * v); }
};

// The ellipse of centre (cx, cy), one semi-axis to (mx, my) and the other `minor` long.
// OpenCASCADE's major axis is the longer one, so the other semi-axis takes that role when
// it is longer; either way the ellipse runs counter-clockwise about the plane's normal.
gp_Elips plane_ellipse(const Frame& frame, double cx, double cy, double mx, double my,
                       double minor, uint32_t id) {
    const double ux = mx - cx;
    const double uy = my - cy;
    const double a = std::hypot(ux, uy);
    const double b = std::abs(minor);
    if (!(a > Precision::Confusion()) || !(b > Precision::Confusion())) {
        throw std::runtime_error("ellipse " + std::to_string(id) + " has a semi-axis of no length");
    }
    const gp_Dir normal = frame.axes.Direction();
    const gp_Dir along(frame.x * (ux / a) + frame.y * (uy / a));
    if (a >= b) {
        return gp_Elips(gp_Ax2(frame.at(cx, cy), normal, along), a, b);
    }
    return gp_Elips(gp_Ax2(frame.at(cx, cy), normal, normal.Crossed(along)), b, a);
}

// The B-spline of a spline segment on the plane: its poles placed by the frame, its flat
// knot list folded into distinct knots and multiplicities.
Handle(Geom_BSplineCurve) plane_spline(const Frame& frame, const SegmentData& seg) {
    const int n = static_cast<int>(seg.weights.size());
    if (n < 2 || seg.poles.size() != 2 * seg.weights.size()) {
        throw std::runtime_error("spline " + std::to_string(seg.id) + " has malformed poles");
    }
    TColgp_Array1OfPnt poles(1, n);
    TColStd_Array1OfReal weights(1, n);
    for (int i = 0; i < n; ++i) {
        poles.SetValue(i + 1, frame.at(seg.poles[2 * i], seg.poles[2 * i + 1]));
        weights.SetValue(i + 1, seg.weights[i]);
    }
    std::vector<double> distinct;
    std::vector<int> multiplicity;
    for (const double k : seg.knots) {
        if (!distinct.empty() && k == distinct.back()) {
            ++multiplicity.back();
        } else {
            distinct.push_back(k);
            multiplicity.push_back(1);
        }
    }
    const int m = static_cast<int>(distinct.size());
    TColStd_Array1OfReal knots(1, m);
    TColStd_Array1OfInteger mults(1, m);
    for (int i = 0; i < m; ++i) {
        knots.SetValue(i + 1, distinct[i]);
        mults.SetValue(i + 1, multiplicity[i]);
    }
    return new Geom_BSplineCurve(poles, weights, knots, mults, static_cast<int>(seg.degree));
}

TopoDS_Edge make_edge(const SegmentData& seg, const Frame& frame) {
    switch (seg.kind) {
    case SegmentKind::Spline: {
        BRepBuilderAPI_MakeEdge maker(plane_spline(frame, seg));
        if (maker.IsDone()) {
            return maker.Edge();
        }
        break;
    }
    case SegmentKind::Line: {
        BRepBuilderAPI_MakeEdge maker(frame.at(seg.x0, seg.y0), frame.at(seg.x1, seg.y1));
        if (maker.IsDone()) {
            return maker.Edge();
        }
        break;
    }
    case SegmentKind::Arc: {
        GC_MakeArcOfCircle arc(frame.at(seg.x0, seg.y0), frame.at(seg.x1, seg.y1),
                               frame.at(seg.x2, seg.y2));
        if (arc.IsDone()) {
            const Handle(Geom_Curve) curve = arc.Value();
            BRepBuilderAPI_MakeEdge maker(curve);
            if (maker.IsDone()) {
                return maker.Edge();
            }
        }
        break;
    }
    case SegmentKind::Circle: {
        const gp_Circ circle(
            gp_Ax2(frame.at(seg.x0, seg.y0), frame.axes.Direction(), frame.axes.XDirection()),
            seg.r);
        BRepBuilderAPI_MakeEdge maker(circle);
        if (maker.IsDone()) {
            return maker.Edge();
        }
        break;
    }
    case SegmentKind::Ellipse: {
        BRepBuilderAPI_MakeEdge maker(
            plane_ellipse(frame, seg.x0, seg.y0, seg.x1, seg.y1, seg.r, seg.id));
        if (maker.IsDone()) {
            return maker.Edge();
        }
        break;
    }
    case SegmentKind::EllipticArc: {
        const gp_Elips ellipse =
            plane_ellipse(frame, seg.x3, seg.y3, seg.x4, seg.y4, seg.r, seg.id);
        const gp_Pnt start = frame.at(seg.x0, seg.y0);
        const gp_Pnt mid = frame.at(seg.x1, seg.y1);
        const gp_Pnt end = frame.at(seg.x2, seg.y2);
        // Counter-clockwise from start to end when the middle comes first that way;
        // otherwise the arc is the counter-clockwise one from end to start, reversed.
        const double turn = 2.0 * std::acos(-1.0);
        const double t0 = ElCLib::Parameter(ellipse, start);
        const double to_mid = std::fmod(ElCLib::Parameter(ellipse, mid) - t0 + 2.0 * turn, turn);
        const double to_end = std::fmod(ElCLib::Parameter(ellipse, end) - t0 + 2.0 * turn, turn);
        const bool ccw = to_mid < to_end;
        GC_MakeArcOfEllipse arc(ellipse, ccw ? start : end, ccw ? end : start, true);
        if (arc.IsDone()) {
            BRepBuilderAPI_MakeEdge maker(arc.Value());
            if (maker.IsDone()) {
                return ccw ? maker.Edge() : TopoDS::Edge(maker.Edge().Reversed());
            }
        }
        break;
    }
    default:
        break;
    }
    throw std::runtime_error("cannot build profile segment " + std::to_string(seg.id));
}

gp_Pnt edge_midpoint(const TopoDS_Edge& edge) {
    const BRepAdaptor_Curve curve(edge);
    return curve.Value(0.5 * (curve.FirstParameter() + curve.LastParameter()));
}

struct SegmentMark {
    std::uint32_t id;
    gp_Pnt midpoint;
};

TopoDS_Wire make_wire(const LoopData& loop, const Frame& frame,
                      std::vector<SegmentMark>& marks) {
    BRepBuilderAPI_MakeWire wire;
    for (const SegmentData& seg : loop.segments) {
        const TopoDS_Edge edge = make_edge(seg, frame);
        marks.push_back(SegmentMark{seg.id, edge_midpoint(edge)});
        wire.Add(edge);
        if (!wire.IsDone()) {
            throw std::runtime_error("profile segment " + std::to_string(seg.id) +
                                     " does not connect to the previous one");
        }
    }
    return wire.Wire();
}

// Wire building may copy edges, so segments are matched back to edges geometrically.
bool find_segment(const TopoDS_Edge& edge, const std::vector<SegmentMark>& marks,
                  std::uint32_t& id) {
    const gp_Pnt mid = edge_midpoint(edge);
    double best = 1e300;
    for (const SegmentMark& mark : marks) {
        const double d = mid.Distance(mark.midpoint);
        if (d < best) {
            best = d;
            id = mark.id;
        }
    }
    return best < 1e-4;
}

TopoDS_Face make_region_face(const RegionData& region, const Frame& frame,
                             std::vector<SegmentMark>& marks) {
    if (region.loops.empty()) {
        throw std::invalid_argument("profile region without boundary");
    }
    const gp_Pln plane(frame.axes);
    // Inside = true orients the outer wire so the face is the bounded side.
    BRepBuilderAPI_MakeFace face(plane, make_wire(region.loops[0], frame, marks),
                                 Standard_True);
    if (!face.IsDone()) {
        throw std::runtime_error("cannot build a face from the profile's outer boundary");
    }
    for (std::size_t i = 1; i < region.loops.size(); ++i) {
        // Orient the hole like a bounded face, then reverse it.
        BRepBuilderAPI_MakeFace hole(plane, make_wire(region.loops[i], frame, marks),
                                     Standard_True);
        if (!hole.IsDone()) {
            throw std::runtime_error("cannot build a hole of the profile");
        }
        const TopoDS_Wire hole_wire = BRepTools::OuterWire(hole.Face());
        face.Add(TopoDS::Wire(hole_wire.Reversed()));
    }
    return face.Face();
}

// The profile as one face per region (a compound when there are several), lying on the
// plane and facing along its normal.
TopoDS_Shape make_profile_base(rust::Slice<const RegionData> regions, const Frame& frame,
                               std::vector<SegmentMark>& marks) {
    if (regions.empty()) {
        throw std::invalid_argument("profile has no closed region");
    }
    std::vector<TopoDS_Face> faces;
    for (const RegionData& region : regions) {
        faces.push_back(make_region_face(region, frame, marks));
    }
    if (faces.size() == 1) {
        return faces[0];
    }
    BRep_Builder builder;
    TopoDS_Compound compound;
    builder.MakeCompound(compound);
    for (const TopoDS_Face& face : faces) {
        builder.Add(compound, face);
    }
    return compound;
}

// Side faces swept from the profile's edges, named by segment id.
void record_profile_faces(BRepBuilderAPI_MakeShape& sweep, const TopoDS_Shape& base,
                          const std::vector<SegmentMark>& marks,
                          const TopTools_IndexedMapOfShape& result_faces, OpResultData& out) {
    TopTools_IndexedMapOfShape base_edges;
    TopExp::MapShapes(base, TopAbs_EDGE, base_edges);
    for (int i = 1; i <= base_edges.Extent(); ++i) {
        std::uint32_t id = 0;
        if (find_segment(TopoDS::Edge(base_edges(i)), marks, id)) {
            add_sources(out, result_faces, sweep.Generated(base_edges(i)),
                        SourceKind::ProfileSegment, 0, id);
        }
    }
}

// Faces the sweep's history left without a source, matched to the profile edge lying on them.
// OCCT 8 no longer reports the planar faces of a revolve through Generated(); a revolved
// face still contains its profile edge (at angle zero), so the edge's middle lies on it.
void record_unnamed_profile_faces(const TopoDS_Shape& base,
                                  const std::vector<SegmentMark>& marks,
                                  const TopTools_IndexedMapOfShape& result_faces,
                                  OpResultData& out) {
    TopTools_IndexedMapOfShape base_edges;
    TopExp::MapShapes(base, TopAbs_EDGE, base_edges);
    for (int f = 1; f <= result_faces.Extent(); ++f) {
        if (!out.faces[static_cast<std::size_t>(f - 1)].sources.empty()) {
            continue;
        }
        const TopoDS_Face& face = TopoDS::Face(result_faces(f));
        for (int i = 1; i <= base_edges.Extent(); ++i) {
            const TopoDS_Edge& edge = TopoDS::Edge(base_edges(i));
            std::uint32_t id = 0;
            if (!find_segment(edge, marks, id)) {
                continue;
            }
            const BRepAdaptor_Curve curve(edge);
            const gp_Pnt middle =
                curve.Value((curve.FirstParameter() + curve.LastParameter()) / 2.0);
            BRepExtrema_DistShapeShape distance(BRepBuilderAPI_MakeVertex(middle).Vertex(), face);
            if (distance.IsDone() && distance.Value() < 1e-6) {
                add_source(out, result_faces, face, SourceKind::ProfileSegment, 0, id);
                break;
            }
        }
    }
}

// ---- Topology helpers ----------------------------------------------------------------------

AxisData axis_data(const gp_Ax1& axis) {
    AxisData data{};
    data.ox = axis.Location().X();
    data.oy = axis.Location().Y();
    data.oz = axis.Location().Z();
    data.dx = axis.Direction().X();
    data.dy = axis.Direction().Y();
    data.dz = axis.Direction().Z();
    return data;
}

SurfaceKind surface_kind(GeomAbs_SurfaceType type) {
    switch (type) {
    case GeomAbs_Plane:
        return SurfaceKind::Plane;
    case GeomAbs_Cylinder:
        return SurfaceKind::Cylinder;
    case GeomAbs_Cone:
        return SurfaceKind::Cone;
    case GeomAbs_Sphere:
        return SurfaceKind::Sphere;
    case GeomAbs_Torus:
        return SurfaceKind::Torus;
    case GeomAbs_BezierSurface:
    case GeomAbs_BSplineSurface:
        return SurfaceKind::BSpline;
    default:
        return SurfaceKind::Other;
    }
}

CurveKind curve_kind(GeomAbs_CurveType type) {
    switch (type) {
    case GeomAbs_Line:
        return CurveKind::Line;
    case GeomAbs_Circle:
        return CurveKind::Circle;
    case GeomAbs_Ellipse:
        return CurveKind::Ellipse;
    case GeomAbs_BezierCurve:
    case GeomAbs_BSplineCurve:
        return CurveKind::BSpline;
    default:
        return CurveKind::Other;
    }
}

void push_unique(rust::Vec<std::uint32_t>& values, std::uint32_t value) {
    if (std::find(values.begin(), values.end(), value) == values.end()) {
        values.push_back(value);
    }
}

// Refuses what OCCT's builders made but could not really make: they can report success on
// a shell thicker than the part or a fillet too big for its faces, leaving invalid shapes.
void check_valid(const TopoDS_Shape& shape, const std::string& failure) {
    if (shape.IsNull() || !BRepCheck_Analyzer(shape).IsValid()) {
        throw std::runtime_error(failure);
    }
}

const char* const SHELL_FAILED = "shell failed (walls too thick for the part?)";

// What a face of a shell made from face `face` of the part is, by where it lies: on the
// face itself (the skin, perhaps rebuilt), or `thickness` away (its wall). Anywhere else is
// a wall turned inside out, which OCCT makes valid but wrong when the wall is thicker than
// a face's curvature (12 mm in a 10 mm radius cylinder).
SourceKind wall_kind(const TopoDS_Shape& face, const TopoDS_Shape& image, double thickness) {
    if (image.IsSame(face)) {
        return SourceKind::InputFace;
    }
    BRepExtrema_DistShapeShape gap(face, image);
    if (!gap.IsDone()) {
        throw std::runtime_error(SHELL_FAILED);
    }
    const double tolerance = 1e-4 + 1e-3 * thickness;
    if (gap.Value() <= tolerance) {
        return SourceKind::InputFace;
    }
    if (std::abs(gap.Value() - thickness) <= tolerance) {
        return SourceKind::OffsetFace;
    }
    throw std::runtime_error(SHELL_FAILED);
}

// A closed hollow part, no face removed: the space between the part and the part offset
// by `offset` (OCCT's thick solid, given no face to open, only makes the offset). History:
// the part's faces, and the offset copies of them, as `shell` reports them.
TopoDS_Shape closed_shell(const TopoDS_Shape& input, const TopTools_IndexedMapOfShape& input_faces,
                          double offset, OpResultData& out) {
    BRepOffsetAPI_MakeOffsetShape grown;
    grown.PerformByJoin(input, offset, 1.0e-6, BRepOffset_Skin, Standard_False, Standard_False,
                        GeomAbs_Intersection);
    if (!grown.IsDone()) {
        throw std::runtime_error(SHELL_FAILED);
    }
    const TopoDS_Shape wall = grown.Shape();
    check_valid(wall, SHELL_FAILED);
    // Inward: the part minus the smaller solid; outward: the bigger one minus the part.
    const bool inward = offset < 0.0;
    BRepAlgoAPI_Cut cut(inward ? input : wall, inward ? wall : input);
    if (!cut.IsDone() || cut.HasErrors()) {
        throw std::runtime_error(SHELL_FAILED);
    }
    const TopoDS_Shape result = cut.Shape();
    check_valid(result, SHELL_FAILED);

    TopTools_IndexedMapOfShape result_faces;
    TopExp::MapShapes(result, TopAbs_FACE, result_faces);
    out = empty_result(result_faces);
    // Where a face of either side of the cut ended up.
    const auto after_cut = [&](const TopoDS_Shape& face, SourceKind kind, std::uint32_t index) {
        if (face.ShapeType() != TopAbs_FACE || cut.IsDeleted(face)) {
            return;
        }
        const TopTools_ListOfShape modified = cut.Modified(face);
        if (modified.IsEmpty()) {
            add_source(out, result_faces, face, kind, 0, index);
        } else {
            add_sources(out, result_faces, modified, kind, 0, index);
        }
    };
    for (int j = 1; j <= input_faces.Extent(); ++j) {
        const auto index = static_cast<std::uint32_t>(j - 1);
        const TopoDS_Shape& face = input_faces(j);
        after_cut(face, SourceKind::InputFace, index);
        const TopTools_ListOfShape modified = grown.Modified(face);
        const TopTools_ListOfShape generated = grown.Generated(face);
        for (const TopTools_ListOfShape* images : {&modified, &generated}) {
            for (TopTools_ListOfShape::Iterator it(*images); it.More(); it.Next()) {
                if (it.Value().ShapeType() == TopAbs_FACE) {
                    after_cut(it.Value(), wall_kind(face, it.Value(), std::abs(offset)), index);
                }
            }
        }
    }
    return result;
}

// Builds a fillet or a chamfer, telling in plain words why the usual failure happens.
void build_blend(BRepFilletAPI_LocalOperation& maker, const char* what) {
    try {
        maker.Build();
    } catch (const Standard_Failure& e) {
        // OCCT's words for edges between faces that meet smoothly.
        if (failure_text(e).find("no suitable edges") != std::string::npos) {
            throw std::runtime_error(std::string(what) +
                                     " failed: the selected edges are smooth (their faces "
                                     "meet tangentially), there is no corner to round");
        }
        throw;
    }
}

const TopoDS_Edge& edge_at(const TopTools_IndexedMapOfShape& edges, std::uint32_t index) {
    if (index >= static_cast<std::uint32_t>(edges.Extent())) {
        throw std::out_of_range("edge index " + std::to_string(index) + " out of range");
    }
    return TopoDS::Edge(edges(static_cast<int>(index) + 1));
}

// ---- The shape arena -----------------------------------------------------------------------

// Every shape of the process, keyed by handle. One arena for every Session, so a handle
// made by a kernel on one thread is valid in a kernel on another: workers rebuild parts
// with sessions of their own and hand the handles back. The lock covers only the map: a
// TopoDS_Shape is a reference-counted handle, copied out before any OCCT work, and OCCT's
// algorithms are safe on different shapes from different threads. Two threads must not
// work on the same shape at once (meshing stores triangulations on its faces); the Rust
// side keeps each part on one thread until it is handed back.
class Arena {
public:
    std::uint64_t insert(const TopoDS_Shape& shape) {
        const std::lock_guard<std::mutex> lock(mutex_);
        const std::uint64_t id = next_id_++;
        shapes_.emplace(id, shape);
        return id;
    }

    // Nothing is thrown while the lock is held.
    TopoDS_Shape get(std::uint64_t shape) const {
        TopoDS_Shape found;
        bool known = false;
        {
            const std::lock_guard<std::mutex> lock(mutex_);
            const auto it = shapes_.find(shape);
            if (it != shapes_.end()) {
                found = it->second;
                known = true;
            }
        }
        if (!known) {
            throw std::out_of_range("unknown shape handle " + std::to_string(shape));
        }
        return found;
    }

    void release(std::uint64_t shape) {
        // The handle leaves the map under the lock; the shape itself is freed outside it,
        // once `removed` goes, in case it is the last reference and freeing takes time.
        TopoDS_Shape removed;
        {
            const std::lock_guard<std::mutex> lock(mutex_);
            const auto it = shapes_.find(shape);
            if (it == shapes_.end()) {
                return;
            }
            removed = std::move(it->second);
            shapes_.erase(it);
        }
    }

private:
    mutable std::mutex mutex_;
    std::unordered_map<std::uint64_t, TopoDS_Shape> shapes_;
    std::uint64_t next_id_ = 1; // 0 is never issued
};

Arena& arena() {
    static Arena instance;
    return instance;
}

} // namespace

std::uint64_t Session::insert(const TopoDS_Shape& shape) {
    return arena().insert(shape);
}

TopoDS_Shape Session::get(std::uint64_t shape) {
    return arena().get(shape);
}

std::uint64_t Session::make_box(double x, double y, double z, double dx, double dy, double dz) {
    return guarded("make_box", [&] {
        BRepPrimAPI_MakeBox maker(gp_Pnt(x, y, z), dx, dy, dz);
        maker.Build();
        if (!maker.IsDone()) {
            throw std::runtime_error("BRepPrimAPI_MakeBox did not complete");
        }
        return insert(maker.Solid());
    });
}

OpResultData Session::extrude(const PlaneData& plane, rust::Slice<const RegionData> regions,
                              double dx, double dy, double dz) {
    return guarded("extrude", [&] {
        const Frame frame(plane);
        const gp_Vec direction(dx, dy, dz);
        if (direction.Magnitude() <= 1e-9) {
            throw std::invalid_argument("extrusion length is zero");
        }

        std::vector<SegmentMark> marks;
        TopoDS_Shape base = make_profile_base(regions, frame, marks);
        // Profile faces point along the plane normal; sweep along the face normal so the
        // solid is never built inside out.
        if (direction.Dot(gp_Vec(frame.axes.Direction())) < 0.0) {
            base.Reverse();
        }

        BRepPrimAPI_MakePrism prism(base, direction);
        prism.Build();
        if (!prism.IsDone()) {
            throw std::runtime_error("BRepPrimAPI_MakePrism did not complete");
        }
        const TopoDS_Shape result = prism.Shape();

        TopTools_IndexedMapOfShape result_faces;
        TopExp::MapShapes(result, TopAbs_FACE, result_faces);
        OpResultData out = empty_result(result_faces);

        record_profile_faces(prism, base, marks, result_faces, out);
        const TopoDS_Shape start_cap = prism.FirstShape();
        const TopoDS_Shape end_cap = prism.LastShape();
        for (TopExp_Explorer it(start_cap, TopAbs_FACE); it.More(); it.Next()) {
            add_source(out, result_faces, it.Current(), SourceKind::StartCap, 0, 0);
        }
        for (TopExp_Explorer it(end_cap, TopAbs_FACE); it.More(); it.Next()) {
            add_source(out, result_faces, it.Current(), SourceKind::EndCap, 0, 0);
        }

        out.shape = insert(result);
        return out;
    });
}

OpResultData Session::loft(rust::Slice<const LoftSectionData> sections, bool ruled) {
    return guarded("loft", [&] {
        if (sections.size() < 2) {
            throw std::invalid_argument("a loft needs two sections at least");
        }
        BRepOffsetAPI_ThruSections loft(Standard_True, ruled ? Standard_True : Standard_False,
                                         1e-6);
        // The first section's edges name the side faces, as an extrusion's profile does.
        std::vector<SegmentMark> marks;
        TopoDS_Wire first;
        for (std::size_t i = 0; i < sections.size(); ++i) {
            const LoftSectionData& section = sections[i];
            if (section.region.loops.empty()) {
                throw std::invalid_argument("a loft section without a contour");
            }
            const Frame frame(section.plane);
            std::vector<SegmentMark> section_marks;
            const TopoDS_Wire wire = make_wire(section.region.loops[0], frame, section_marks);
            if (i == 0) {
                first = wire;
                marks = section_marks;
            }
            loft.AddWire(wire);
        }
        loft.CheckCompatibility(Standard_True);
        loft.Build();
        if (!loft.IsDone()) {
            throw std::runtime_error("the loft could not be made (sections too different?)");
        }
        TopoDS_Shape result = loft.Shape();
        GProp_GProps props;
        BRepGProp::VolumeProperties(result, props);
        if (props.Mass() < 0.0) {
            result.Reverse();
        }
        check_valid(result, "the loft is not a valid solid (do the sections twist?)");

        TopTools_IndexedMapOfShape result_faces;
        TopExp::MapShapes(result, TopAbs_FACE, result_faces);
        OpResultData out = empty_result(result_faces);
        for (TopExp_Explorer it(loft.FirstShape(), TopAbs_FACE); it.More(); it.Next()) {
            add_source(out, result_faces, it.Current(), SourceKind::StartCap, 0, 0);
        }
        for (TopExp_Explorer it(loft.LastShape(), TopAbs_FACE); it.More(); it.Next()) {
            add_source(out, result_faces, it.Current(), SourceKind::EndCap, 0, 0);
        }
        // Side faces: those holding an edge of the first section.
        record_unnamed_profile_faces(first, marks, result_faces, out);

        out.shape = insert(result);
        return out;
    });
}

OpResultData Session::revolve(const PlaneData& plane, rust::Slice<const RegionData> regions,
                              const AxisData& axis, double angle) {
    return guarded("revolve", [&] {
        const double full_turn = 6.283185307179586;
        if (!(angle > 1e-9) || angle > full_turn + 1e-9) {
            throw std::invalid_argument("the angle must be more than 0 and at most 360 degrees");
        }
        const bool full = angle >= full_turn - 1e-9;
        const Frame frame(plane);
        std::vector<SegmentMark> marks;
        const TopoDS_Shape base = make_profile_base(regions, frame, marks);
        const gp_Ax1 ax(gp_Pnt(axis.ox, axis.oy, axis.oz), gp_Dir(axis.dx, axis.dy, axis.dz));

        // No copy of the base, so that Generated() answers for the base's own edges.
        BRepPrimAPI_MakeRevol revol(base, ax, full ? full_turn : angle, Standard_False);
        revol.Build();
        if (!revol.IsDone()) {
            throw std::runtime_error(
                "BRepPrimAPI_MakeRevol did not complete (does the profile cross the axis?)");
        }
        TopoDS_Shape result = revol.Shape();
        // Depending on the turning direction the solid may come out inside out.
        GProp_GProps props;
        BRepGProp::VolumeProperties(result, props);
        if (props.Mass() < 0.0) {
            result.Reverse();
        }

        TopTools_IndexedMapOfShape result_faces;
        TopExp::MapShapes(result, TopAbs_FACE, result_faces);
        OpResultData out = empty_result(result_faces);
        record_profile_faces(revol, base, marks, result_faces, out);
        // Caps first: the start cap holds every profile edge, so the matching below would
        // otherwise take it for a side face.
        if (!full) {
            for (TopExp_Explorer it(revol.FirstShape(), TopAbs_FACE); it.More(); it.Next()) {
                add_source(out, result_faces, it.Current(), SourceKind::StartCap, 0, 0);
            }
            for (TopExp_Explorer it(revol.LastShape(), TopAbs_FACE); it.More(); it.Next()) {
                add_source(out, result_faces, it.Current(), SourceKind::EndCap, 0, 0);
            }
        }
        record_unnamed_profile_faces(base, marks, result_faces, out);

        out.shape = insert(result);
        return out;
    });
}

OpResultData Session::sweep(const PlaneData& plane, rust::Slice<const RegionData> regions,
                            const PlaneData& path_plane, rust::Slice<const SegmentData> path) {
    return guarded("sweep", [&] {
        if (path.empty()) {
            throw std::invalid_argument("the path has no curve");
        }
        const Frame frame(plane);
        std::vector<SegmentMark> marks;
        const TopoDS_Shape base = make_profile_base(regions, frame, marks);

        // The spine: the path's curves as one wire, in the order given.
        const Frame path_frame(path_plane);
        BRepBuilderAPI_MakeWire spine;
        for (const SegmentData& seg : path) {
            spine.Add(make_edge(seg, path_frame));
            if (!spine.IsDone()) {
                throw std::runtime_error("path segment " + std::to_string(seg.id) +
                                         " does not connect to the previous one");
            }
        }
        const TopoDS_Wire wire = spine.Wire();
        const bool closed = BRep_Tool::IsClosed(wire);

        // Corrected Frenet: the profile keeps its angle to the path through bends, and does
        // not spin about a straight run, as a SolidWorks sweep with "follow path".
        BRepOffsetAPI_MakePipe pipe(wire, base, GeomFill_IsCorrectedFrenet, Standard_False);
        pipe.Build();
        if (!pipe.IsDone()) {
            throw std::runtime_error(
                "the sweep did not complete (does the profile turn through itself along the path?)");
        }
        TopoDS_Shape result = pipe.Shape();
        check_valid(result, "the sweep made an invalid solid (a bend tighter than the profile?)");
        // Depending on the path direction the solid may come out inside out.
        GProp_GProps props;
        BRepGProp::VolumeProperties(result, props);
        if (props.Mass() < 0.0) {
            result.Reverse();
        }

        TopTools_IndexedMapOfShape result_faces;
        TopExp::MapShapes(result, TopAbs_FACE, result_faces);
        OpResultData out = empty_result(result_faces);
        if (!closed) {
            // Caps first, as in revolve: the start cap holds every profile edge.
            for (TopExp_Explorer it(pipe.FirstShape(), TopAbs_FACE); it.More(); it.Next()) {
                add_source(out, result_faces, it.Current(), SourceKind::StartCap, 0, 0);
            }
            for (TopExp_Explorer it(pipe.LastShape(), TopAbs_FACE); it.More(); it.Next()) {
                add_source(out, result_faces, it.Current(), SourceKind::EndCap, 0, 0);
            }
        }
        record_profile_faces(pipe, base, marks, result_faces, out);
        record_unnamed_profile_faces(base, marks, result_faces, out);

        out.shape = insert(result);
        return out;
    });
}

OpResultData Session::shell(std::uint64_t shape, rust::Slice<const std::uint32_t> faces,
                            double offset) {
    return guarded("shell", [&] {
        if (!(std::abs(offset) > 1e-9)) {
            throw std::invalid_argument("the wall thickness is zero");
        }
        const TopoDS_Shape input = get(shape);
        TopTools_IndexedMapOfShape input_faces;
        TopExp::MapShapes(input, TopAbs_FACE, input_faces);
        TopTools_ListOfShape removed;
        TopTools_IndexedMapOfShape opened;
        for (const std::uint32_t index : faces) {
            if (index >= static_cast<std::uint32_t>(input_faces.Extent())) {
                throw std::out_of_range("face index " + std::to_string(index) + " out of range");
            }
            removed.Append(input_faces(static_cast<int>(index) + 1));
            opened.Add(input_faces(static_cast<int>(index) + 1));
        }
        if (removed.IsEmpty()) {
            OpResultData out{};
            const TopoDS_Shape result = closed_shell(input, input_faces, offset, out);
            out.shape = insert(result);
            return out;
        }

        BRepOffsetAPI_MakeThickSolid maker;
        maker.MakeThickSolidByJoin(input, removed, offset, 1.0e-6, BRepOffset_Skin,
                                   Standard_False, Standard_False, GeomAbs_Intersection);
        maker.Build();
        if (!maker.IsDone()) {
            throw std::runtime_error(SHELL_FAILED);
        }
        const TopoDS_Shape result = maker.Shape();
        check_valid(result, SHELL_FAILED);

        TopTools_IndexedMapOfShape result_faces;
        TopExp::MapShapes(result, TopAbs_FACE, result_faces);
        OpResultData out = empty_result(result_faces);
        for (int j = 1; j <= input_faces.Extent(); ++j) {
            const TopoDS_Shape& face = input_faces(j);
            const auto index = static_cast<std::uint32_t>(j - 1);
            // The original faces stay as the skin. Depending on the OCCT version, their
            // offset copies are reported as modified or as generated: take both.
            add_source(out, result_faces, face, SourceKind::InputFace, 0, index);
            // Both may return the same internal list, so each is copied before the next call.
            const TopTools_ListOfShape modified = maker.Modified(face);
            const TopTools_ListOfShape generated = maker.Generated(face);
            for (const TopTools_ListOfShape* images : {&modified, &generated}) {
                for (TopTools_ListOfShape::Iterator it(*images); it.More(); it.Next()) {
                    if (it.Value().ShapeType() != TopAbs_FACE ||
                        result_faces.FindIndex(it.Value()) <= 0) {
                        continue;
                    }
                    // What a removed face leaves is the rim closing the walls there.
                    const SourceKind kind =
                        opened.Contains(face)
                            ? (it.Value().IsSame(face) ? SourceKind::InputFace
                                                       : SourceKind::OffsetFace)
                            : wall_kind(face, it.Value(), std::abs(offset));
                    add_source(out, result_faces, it.Value(), kind, 0, index);
                }
            }
        }
        record_generated_faces(maker, input, 0, TopAbs_EDGE, SourceKind::InputEdge,
                               result_faces, out);
        record_generated_faces(maker, input, 0, TopAbs_VERTEX, SourceKind::InputVertex,
                               result_faces, out);

        out.shape = insert(result);
        return out;
    });
}

OpResultData Session::transform(std::uint64_t shape, rust::Slice<const double> rows) {
    return guarded("transform", [&] {
        if (rows.size() != 12) {
            throw std::invalid_argument("a transform needs 12 values");
        }
        const TopoDS_Shape input = get(shape);
        gp_Trsf trsf;
        trsf.SetValues(rows[0], rows[1], rows[2], rows[3], rows[4], rows[5], rows[6], rows[7],
                       rows[8], rows[9], rows[10], rows[11]);
        BRepBuilderAPI_Transform maker(input, trsf, Standard_True);
        if (!maker.IsDone()) {
            throw std::runtime_error("transform failed");
        }
        const TopoDS_Shape result = maker.Shape();

        TopTools_IndexedMapOfShape result_faces;
        TopExp::MapShapes(result, TopAbs_FACE, result_faces);
        OpResultData out = empty_result(result_faces);
        TopTools_IndexedMapOfShape input_faces;
        TopExp::MapShapes(input, TopAbs_FACE, input_faces);
        for (int j = 1; j <= input_faces.Extent(); ++j) {
            add_source(out, result_faces, maker.ModifiedShape(input_faces(j)),
                       SourceKind::InputFace, 0, static_cast<std::uint32_t>(j - 1));
        }

        out.shape = insert(result);
        return out;
    });
}

OpResultData Session::solid_from_patches(rust::Slice<const double> poles) {
    return guarded("solid from patches", [&] {
        constexpr std::size_t per_patch = 48;
        if (poles.empty() || poles.size() % per_patch != 0) {
            throw std::invalid_argument("a patch has 16 control points of three numbers each");
        }
        const std::size_t count = poles.size() / per_patch;
        if (count > static_cast<std::size_t>(std::numeric_limits<int>::max())) {
            throw std::invalid_argument("too many patches");
        }
        for (const double v : poles) {
            if (!std::isfinite(v)) {
                throw std::invalid_argument("a control point is not a finite position");
            }
        }
        // The patches share their edges' control points exactly, so the sewing finds every
        // edge at once; the tolerance only absorbs rounding.
        BRepBuilderAPI_Sewing sewing(1e-6);
        std::vector<TopoDS_Face> faces;
        faces.reserve(count);
        for (std::size_t p = 0; p < count; ++p) {
            TColgp_Array2OfPnt grid(1, 4, 1, 4);
            for (int i = 0; i < 4; ++i) {
                for (int j = 0; j < 4; ++j) {
                    const std::size_t at = per_patch * p + 12 * static_cast<std::size_t>(i) +
                                           3 * static_cast<std::size_t>(j);
                    grid.SetValue(i + 1, j + 1, gp_Pnt(poles[at], poles[at + 1], poles[at + 2]));
                }
            }
            Handle(Geom_BezierSurface) surface = new Geom_BezierSurface(grid);
            BRepBuilderAPI_MakeFace make(surface, Precision::Confusion());
            if (!make.IsDone()) {
                throw std::runtime_error("a patch of the form makes no face");
            }
            faces.push_back(make.Face());
            sewing.Add(faces.back());
        }
        sewing.Perform();
        const TopoDS_Shape sewn = sewing.SewedShape();
        TopoDS_Shell shell;
        int shells = 0;
        for (TopExp_Explorer it(sewn, TopAbs_SHELL); it.More(); it.Next()) {
            shell = TopoDS::Shell(it.Current());
            ++shells;
        }
        if (shells != 1) {
            throw std::runtime_error("the patches of the form do not join into one surface");
        }
        if (!BRep_Tool::IsClosed(shell)) {
            throw std::runtime_error("the patches of the form do not close a volume");
        }
        shell.Closed(Standard_True);
        BRepBuilderAPI_MakeSolid solid(shell);
        if (!solid.IsDone()) {
            throw std::runtime_error("the surface of the form makes no solid");
        }
        TopoDS_Shape result = solid.Solid();
        GProp_GProps props;
        BRepGProp::VolumeProperties(result, props);
        if (props.Mass() < 0.0) {
            result.Reverse();
        }
        check_valid(result, "the solid made from the form is not valid");

        TopTools_IndexedMapOfShape result_faces;
        TopExp::MapShapes(result, TopAbs_FACE, result_faces);
        OpResultData out = empty_result(result_faces);
        for (std::size_t p = 0; p < count; ++p) {
            const TopoDS_Face& face = faces[p];
            const TopoDS_Shape sewn_face = sewing.IsModified(face) ? sewing.Modified(face) : face;
            add_source(out, result_faces, sewn_face, SourceKind::Patch, 0,
                       static_cast<std::uint32_t>(p));
        }
        out.shape = insert(result);
        return out;
    });
}

rust::Vec<std::uint8_t> Session::write_brep(std::uint64_t shape) {
    return guarded("write BRep", [&] {
        std::ostringstream stream(std::ios::out | std::ios::binary);
        // The geometry only: meshes are made again at the precision the display wants.
        BinTools::Write(get(shape), stream, Standard_False, Standard_False,
                        BinTools_FormatVersion_CURRENT);
        if (!stream) {
            throw std::runtime_error("the shape could not be written");
        }
        const std::string bytes = stream.str();
        rust::Vec<std::uint8_t> out;
        out.reserve(bytes.size());
        for (const char b : bytes) {
            out.push_back(static_cast<std::uint8_t>(b));
        }
        return out;
    });
}

std::uint64_t Session::read_brep(rust::Slice<const std::uint8_t> bytes) {
    return guarded("read BRep", [&] {
        std::istringstream stream(
            std::string(reinterpret_cast<const char*>(bytes.data()), bytes.size()),
            std::ios::in | std::ios::binary);
        TopoDS_Shape shape;
        BinTools::Read(shape, stream);
        if (shape.IsNull()) {
            throw std::runtime_error("the bytes hold no shape");
        }
        return insert(shape);
    });
}

OpResultData Session::solid_from_mesh(rust::Slice<const double> points,
                                      rust::Slice<const std::uint32_t> triangles) {
    return guarded("solid from mesh", [&] {
        if (points.size() % 3 != 0 || triangles.size() % 3 != 0 || triangles.empty()) {
            throw std::invalid_argument("a mesh needs points and triangles, in threes");
        }
        const std::size_t nodes = points.size() / 3;
        const std::size_t count = triangles.size() / 3;
        if (nodes > static_cast<std::size_t>(std::numeric_limits<int>::max()) || count > static_cast<std::size_t>(std::numeric_limits<int>::max())) {
            throw std::invalid_argument("too many triangles");
        }
        Handle(Poly_Triangulation) mesh = new Poly_Triangulation(
            static_cast<int>(nodes), static_cast<int>(count), Standard_False);
        for (std::size_t i = 0; i < nodes; ++i) {
            mesh->SetNode(static_cast<int>(i) + 1,
                          gp_Pnt(points[3 * i], points[3 * i + 1], points[3 * i + 2]));
        }
        for (std::size_t t = 0; t < count; ++t) {
            const std::uint32_t a = triangles[3 * t];
            const std::uint32_t b = triangles[3 * t + 1];
            const std::uint32_t c = triangles[3 * t + 2];
            if (a >= nodes || b >= nodes || c >= nodes) {
                throw std::invalid_argument("a triangle refers to a point past the points");
            }
            mesh->SetTriangle(static_cast<int>(t) + 1,
                              Poly_Triangle(static_cast<int>(a) + 1, static_cast<int>(b) + 1,
                                            static_cast<int>(c) + 1));
        }
        BRepBuilderAPI_MakeShapeOnMesh maker(mesh);
        maker.Build();
        if (!maker.IsDone()) {
            throw std::runtime_error("the triangles make no shell");
        }
        // The faces come back loose, their edges shared: one shell of them all.
        BRep_Builder builder;
        TopoDS_Shell shell;
        builder.MakeShell(shell);
        for (TopExp_Explorer face(maker.Shape(), TopAbs_FACE); face.More(); face.Next()) {
            builder.Add(shell, face.Current());
        }
        if (!BRep_Tool::IsClosed(shell)) {
            throw std::runtime_error("the triangles do not close a volume");
        }
        shell.Closed(Standard_True);
        BRepBuilderAPI_MakeSolid solid(shell);
        if (!solid.IsDone()) {
            throw std::runtime_error("the shell makes no solid");
        }
        TopoDS_Shape result = solid.Solid();
        GProp_GProps props;
        BRepGProp::VolumeProperties(result, props);
        if (props.Mass() < 0.0) {
            result.Reverse();
        }
        check_valid(result, "the solid made from the triangles is not valid");
        // Triangles lying in one plane (where the part meets a flat face of a body kept, a
        // flat side of the starting shape or of an obstacle) merged into one face, so the
        // part has flat faces to select, sketch on and mate to instead of hundreds of
        // triangles. Only planes that agree to a nanoradian: merging looser leaves the
        // merged face's corners off its plane. A merge that fails or leaves an invalid
        // solid is dropped, the triangles kept as they are.
        try {
            ShapeUpgrade_UnifySameDomain unify(result, Standard_True, Standard_True,
                                               Standard_False);
            unify.SetAngularTolerance(1e-9);
            unify.Build();
            const TopoDS_Shape merged = unify.Shape();
            if (!merged.IsNull() && merged.ShapeType() == TopAbs_SOLID &&
                BRepCheck_Analyzer(merged).IsValid()) {
                result = merged;
            }
        } catch (const Standard_Failure&) {
        } catch (const std::exception&) {
        }

        TopTools_IndexedMapOfShape result_faces;
        TopExp::MapShapes(result, TopAbs_FACE, result_faces);
        OpResultData out = empty_result(result_faces);
        out.shape = insert(result);
        return out;
    });
}

OpResultData Session::boolean_op(std::uint8_t kind, std::uint64_t target,
                                 rust::Slice<const std::uint64_t> tools) {
    return guarded("boolean", [&] {
        if (tools.empty()) {
            throw std::invalid_argument("a boolean needs a tool");
        }
        const TopoDS_Shape a = get(target);
        std::vector<TopoDS_Shape> tool_shapes;
        TopTools_ListOfShape arguments;
        TopTools_ListOfShape tool_list;
        arguments.Append(a);
        for (const std::uint64_t id : tools) {
            tool_shapes.push_back(get(id));
            tool_list.Append(tool_shapes.back());
        }

        std::unique_ptr<BRepAlgoAPI_BooleanOperation> op;
        switch (kind) {
        case 0:
            op = std::make_unique<BRepAlgoAPI_Fuse>();
            break;
        case 1:
            op = std::make_unique<BRepAlgoAPI_Cut>();
            break;
        case 2:
            op = std::make_unique<BRepAlgoAPI_Common>();
            break;
        default:
            throw std::invalid_argument("unknown boolean kind " + std::to_string(kind));
        }
        // All the tools in one operation: one boolean per tool would redo the work on a
        // target that grows with each (a pattern of n holes cost n² before).
        op->SetArguments(arguments);
        op->SetTools(tool_list);
        // Let OCCT share the work of one boolean across the cores: the intersections of
        // the face pairs and the building of the split faces run in parallel, and the
        // result is gathered in the same order as in serial mode, so the faces, their
        // order and the history are identical (checked by the determinism test in
        // oxyde-tests, whose dumps were diffed between the two modes). A section cut
        // through a 2400-face imported solid takes 5-35% less time for it, a third on
        // its slowest plane.
        op->SetRunParallel(true);
        op->Build();
        if (!op->IsDone() || op->HasErrors()) {
            throw std::runtime_error("boolean operation failed");
        }
        // Merge coplanar faces and collinear edges left by the operation; history is kept.
        op->SimplifyResult();
        const TopoDS_Shape result = op->Shape();

        TopTools_IndexedMapOfShape result_faces;
        TopExp::MapShapes(result, TopAbs_FACE, result_faces);
        OpResultData out = empty_result(result_faces);
        record_kept_faces(*op, a, 0, result_faces, out);
        for (std::size_t k = 0; k < tool_shapes.size(); ++k) {
            record_kept_faces(*op, tool_shapes[k], static_cast<std::uint32_t>(k + 1),
                              result_faces, out);
        }

        out.shape = insert(result);
        return out;
    });
}

OpResultData Session::fillet(std::uint64_t shape, rust::Slice<const std::uint32_t> edges,
                             double radius) {
    return guarded("fillet", [&] {
        if (edges.empty()) {
            throw std::invalid_argument("no edges to fillet");
        }
        const TopoDS_Shape input = get(shape);
        TopTools_IndexedMapOfShape input_edges;
        TopExp::MapShapes(input, TopAbs_EDGE, input_edges);

        BRepFilletAPI_MakeFillet maker(input);
        for (const std::uint32_t index : edges) {
            maker.Add(radius, edge_at(input_edges, index));
        }
        build_blend(maker, "fillet");
        const char* const failed = "fillet failed (radius too large for the selected edges?)";
        if (!maker.IsDone()) {
            throw std::runtime_error(failed);
        }
        const TopoDS_Shape result = maker.Shape();
        check_valid(result, failed);

        TopTools_IndexedMapOfShape result_faces;
        TopExp::MapShapes(result, TopAbs_FACE, result_faces);
        OpResultData out = empty_result(result_faces);
        record_kept_faces(maker, input, 0, result_faces, out);
        record_generated_faces(maker, input, 0, TopAbs_EDGE, SourceKind::InputEdge,
                               result_faces, out);
        record_generated_faces(maker, input, 0, TopAbs_VERTEX, SourceKind::InputVertex,
                               result_faces, out);

        out.shape = insert(result);
        return out;
    });
}

OpResultData Session::chamfer(std::uint64_t shape, rust::Slice<const std::uint32_t> edges,
                              double distance) {
    return guarded("chamfer", [&] {
        if (edges.empty()) {
            throw std::invalid_argument("no edges to chamfer");
        }
        const TopoDS_Shape input = get(shape);
        TopTools_IndexedMapOfShape input_edges;
        TopExp::MapShapes(input, TopAbs_EDGE, input_edges);

        BRepFilletAPI_MakeChamfer maker(input);
        for (const std::uint32_t index : edges) {
            maker.Add(distance, edge_at(input_edges, index));
        }
        build_blend(maker, "chamfer");
        const char* const failed = "chamfer failed (distance too large for the selected edges?)";
        if (!maker.IsDone()) {
            throw std::runtime_error(failed);
        }
        const TopoDS_Shape result = maker.Shape();
        check_valid(result, failed);

        TopTools_IndexedMapOfShape result_faces;
        TopExp::MapShapes(result, TopAbs_FACE, result_faces);
        OpResultData out = empty_result(result_faces);
        record_kept_faces(maker, input, 0, result_faces, out);
        record_generated_faces(maker, input, 0, TopAbs_EDGE, SourceKind::InputEdge,
                               result_faces, out);
        record_generated_faces(maker, input, 0, TopAbs_VERTEX, SourceKind::InputVertex,
                               result_faces, out);

        out.shape = insert(result);
        return out;
    });
}

OpResultData Session::chamfer_with(std::uint64_t shape, rust::Slice<const std::uint32_t> edges,
                                   rust::Slice<const std::uint32_t> faces, double first,
                                   std::uint8_t kind, double second) {
    return guarded("chamfer", [&] {
        if (edges.empty() || edges.size() != faces.size()) {
            throw std::invalid_argument("each edge to chamfer needs its reference face");
        }
        const TopoDS_Shape input = get(shape);
        TopTools_IndexedMapOfShape input_edges;
        TopExp::MapShapes(input, TopAbs_EDGE, input_edges);
        TopTools_IndexedMapOfShape input_faces;
        TopExp::MapShapes(input, TopAbs_FACE, input_faces);

        BRepFilletAPI_MakeChamfer maker(input);
        for (std::size_t i = 0; i < edges.size(); ++i) {
            const TopoDS_Edge& edge = edge_at(input_edges, edges[i]);
            if (faces[i] >= static_cast<std::uint32_t>(input_faces.Extent())) {
                throw std::out_of_range("no such face to chamfer along");
            }
            const TopoDS_Face& face = TopoDS::Face(input_faces(static_cast<int>(faces[i]) + 1));
            if (kind == 1) {
                maker.AddDA(first, second, edge, face);
            } else {
                maker.Add(first, second, edge, face);
            }
        }
        build_blend(maker, "chamfer");
        const char* const failed = "chamfer failed (sizes too large for the selected edges?)";
        if (!maker.IsDone()) {
            throw std::runtime_error(failed);
        }
        const TopoDS_Shape result = maker.Shape();
        check_valid(result, failed);

        TopTools_IndexedMapOfShape result_faces;
        TopExp::MapShapes(result, TopAbs_FACE, result_faces);
        OpResultData out = empty_result(result_faces);
        record_kept_faces(maker, input, 0, result_faces, out);
        record_generated_faces(maker, input, 0, TopAbs_EDGE, SourceKind::InputEdge,
                               result_faces, out);
        record_generated_faces(maker, input, 0, TopAbs_VERTEX, SourceKind::InputVertex,
                               result_faces, out);

        out.shape = insert(result);
        return out;
    });
}

void Session::release(std::uint64_t shape) {
    arena().release(shape);
}

TopologyData Session::topology(std::uint64_t shape) const {
    return guarded("topology", [&] {
        const TopoDS_Shape s = get(shape);
        TopTools_IndexedMapOfShape faces;
        TopTools_IndexedMapOfShape edges;
        TopTools_IndexedMapOfShape vertices;
        TopExp::MapShapes(s, TopAbs_FACE, faces);
        TopExp::MapShapes(s, TopAbs_EDGE, edges);
        TopExp::MapShapes(s, TopAbs_VERTEX, vertices);
        TopTools_IndexedDataMapOfShapeListOfShape edge_faces;
        TopExp::MapShapesAndAncestors(s, TopAbs_EDGE, TopAbs_FACE, edge_faces);

        TopologyData topo{};

        for (int i = 1; i <= faces.Extent(); ++i) {
            const TopoDS_Face& face = TopoDS::Face(faces(i));
            FaceData data{};
            const BRepAdaptor_Surface surface(face);
            data.surface = surface_kind(surface.GetType());

            GProp_GProps props;
            BRepGProp::SurfaceProperties(face, props);
            const gp_Pnt centroid = props.CentreOfMass();
            data.area = props.Mass();
            data.cx = centroid.X();
            data.cy = centroid.Y();
            data.cz = centroid.Z();

            if (surface.GetType() == GeomAbs_Plane) {
                // The surface normal is X × Y of the plane's frame: against its main
                // direction when the frame is left-handed, as mirrored copies and some
                // revolved faces have.
                const gp_Pln plane = surface.Plane();
                gp_Dir normal = plane.Axis().Direction();
                if (!plane.Position().Direct()) {
                    normal.Reverse();
                }
                if (face.Orientation() == TopAbs_REVERSED) {
                    normal.Reverse();
                }
                data.has_normal = true;
                data.nx = normal.X();
                data.ny = normal.Y();
                data.nz = normal.Z();
            }
            switch (surface.GetType()) {
            case GeomAbs_Cylinder:
                data.has_axis = true;
                data.axis = axis_data(surface.Cylinder().Axis());
                break;
            case GeomAbs_Cone:
                data.has_axis = true;
                data.axis = axis_data(surface.Cone().Axis());
                break;
            case GeomAbs_Sphere:
                data.has_axis = true;
                data.axis = axis_data(surface.Sphere().Position().Axis());
                break;
            case GeomAbs_Torus:
                data.has_axis = true;
                data.axis = axis_data(surface.Torus().Axis());
                break;
            default:
                break;
            }

            TopTools_IndexedMapOfShape face_edges;
            TopExp::MapShapes(face, TopAbs_EDGE, face_edges);
            for (int j = 1; j <= face_edges.Extent(); ++j) {
                const int index = edges.FindIndex(face_edges(j));
                if (index > 0) {
                    push_unique(data.edges, static_cast<std::uint32_t>(index - 1));
                }
            }
            topo.faces.push_back(std::move(data));
        }

        for (int i = 1; i <= edges.Extent(); ++i) {
            const TopoDS_Edge& edge = TopoDS::Edge(edges(i));
            EdgeData data{};

            TopoDS_Vertex first;
            TopoDS_Vertex last;
            TopExp::Vertices(edge, first, last);
            for (const TopoDS_Vertex& v : {first, last}) {
                if (!v.IsNull()) {
                    const int index = vertices.FindIndex(v);
                    if (index > 0) {
                        push_unique(data.vertices, static_cast<std::uint32_t>(index - 1));
                    }
                }
            }

            gp_Pnt mid;
            if (BRep_Tool::Degenerated(edge)) {
                data.curve = CurveKind::Degenerate;
                data.length = 0.0;
                if (!first.IsNull()) {
                    mid = BRep_Tool::Pnt(first);
                }
            } else {
                const BRepAdaptor_Curve curve(edge);
                data.curve = curve_kind(curve.GetType());
                GProp_GProps props;
                BRepGProp::LinearProperties(edge, props);
                data.length = props.Mass();
                mid = curve.Value(0.5 * (curve.FirstParameter() + curve.LastParameter()));
                if (curve.GetType() == GeomAbs_Line) {
                    data.has_axis = true;
                    data.axis = axis_data(
                        gp_Ax1(curve.Value(curve.FirstParameter()), curve.Line().Direction()));
                } else if (curve.GetType() == GeomAbs_Circle) {
                    data.has_axis = true;
                    data.axis = axis_data(curve.Circle().Axis());
                }
            }
            data.mx = mid.X();
            data.my = mid.Y();
            data.mz = mid.Z();

            if (edge_faces.Contains(edge)) {
                const TopTools_ListOfShape& adjacent = edge_faces.FindFromKey(edge);
                for (TopTools_ListOfShape::Iterator it(adjacent); it.More(); it.Next()) {
                    const int index = faces.FindIndex(it.Value());
                    if (index > 0) {
                        push_unique(data.faces, static_cast<std::uint32_t>(index - 1));
                    }
                }
            }
            topo.edges.push_back(std::move(data));
        }

        for (int i = 1; i <= vertices.Extent(); ++i) {
            const gp_Pnt p = BRep_Tool::Pnt(TopoDS::Vertex(vertices(i)));
            VertexData data{};
            data.x = p.X();
            data.y = p.Y();
            data.z = p.Z();
            topo.vertices.push_back(data);
        }
        return topo;
    });
}

namespace {

/// The triangulation stored on the faces of `s`, and its edges as polylines.
MeshData mesh_of(const TopoDS_Shape& s, double deflection) {
        TopTools_IndexedMapOfShape faces;
        TopTools_IndexedMapOfShape edges;
        TopExp::MapShapes(s, TopAbs_FACE, faces);
        TopExp::MapShapes(s, TopAbs_EDGE, edges);

        MeshData out{};
        for (int i = 1; i <= faces.Extent(); ++i) {
            const TopoDS_Face& face = TopoDS::Face(faces(i));
            FaceMeshData data{};
            TopLoc_Location location;
            const Handle(Poly_Triangulation) triangulation =
                BRep_Tool::Triangulation(face, location);
            if (!triangulation.IsNull()) {
                const gp_Trsf transform = location.Transformation();
                for (int n = 1; n <= triangulation->NbNodes(); ++n) {
                    const gp_Pnt p = triangulation->Node(n).Transformed(transform);
                    data.positions.push_back(static_cast<float>(p.X()));
                    data.positions.push_back(static_cast<float>(p.Y()));
                    data.positions.push_back(static_cast<float>(p.Z()));
                }
                const bool reversed = face.Orientation() == TopAbs_REVERSED;
                for (int t = 1; t <= triangulation->NbTriangles(); ++t) {
                    Standard_Integer a = 0;
                    Standard_Integer b = 0;
                    Standard_Integer c = 0;
                    triangulation->Triangle(t).Get(a, b, c);
                    if (reversed) {
                        std::swap(b, c);
                    }
                    data.indices.push_back(static_cast<std::uint32_t>(a - 1));
                    data.indices.push_back(static_cast<std::uint32_t>(b - 1));
                    data.indices.push_back(static_cast<std::uint32_t>(c - 1));
                }
            }
            out.faces.push_back(std::move(data));
        }

        for (int i = 1; i <= edges.Extent(); ++i) {
            const TopoDS_Edge& edge = TopoDS::Edge(edges(i));
            EdgeLineData data{};
            if (!BRep_Tool::Degenerated(edge)) {
                const BRepAdaptor_Curve curve(edge);
                const GCPnts_TangentialDeflection points(curve, 0.2, deflection);
                for (int k = 1; k <= points.NbPoints(); ++k) {
                    const gp_Pnt p = points.Value(k);
                    data.points.push_back(static_cast<float>(p.X()));
                    data.points.push_back(static_cast<float>(p.Y()));
                    data.points.push_back(static_cast<float>(p.Z()));
                }
            }
            out.edges.push_back(std::move(data));
        }
        return out;
}

} // namespace

MeshData Session::tessellate(std::uint64_t shape, double deflection) const {
    return guarded("tessellate", [&] {
        if (!(deflection > 0.0)) {
            throw std::invalid_argument("deflection must be positive");
        }
        const TopoDS_Shape s = get(shape);
        // Stores a triangulation on every face of the shape (reused by later calls).
        BRepMesh_IncrementalMesh mesher(s, deflection, Standard_False, 0.35, Standard_False);
        return mesh_of(s, deflection);
    });
}

MeshData Session::tessellate_with(std::uint64_t shape, double deflection, double angle) const {
    return guarded("tessellate_with", [&] {
        if (!(deflection > 0.0) || !(angle > 0.0)) {
            throw std::invalid_argument("deflection and angle must be positive");
        }
        const TopoDS_Shape s = get(shape);
        // A triangulation made for display (or an earlier export) would be kept if it
        // were fine enough: start afresh so the mesh is exactly what was asked for.
        BRepTools::Clean(s);
        BRepMesh_IncrementalMesh mesher(s, deflection, Standard_False, angle, Standard_True);
        return mesh_of(s, deflection);
    });
}

double Session::volume(std::uint64_t shape) const {
    return guarded("volume", [&] {
        GProp_GProps props;
        BRepGProp::VolumeProperties(get(shape), props);
        return props.Mass();
    });
}

PointData Session::centre_of_mass(std::uint64_t shape) const {
    return guarded("centre_of_mass", [&] {
        GProp_GProps props;
        BRepGProp::VolumeProperties(get(shape), props);
        const gp_Pnt c = props.CentreOfMass();
        PointData out{};
        out.x = c.X();
        out.y = c.Y();
        out.z = c.Z();
        return out;
    });
}

BoundsData Session::bounds(std::uint64_t shape) const {
    return guarded("bounds", [&] {
        Bnd_Box box;
        // From the geometry, not a triangulation, and without the shape's tolerance.
        BRepBndLib::AddOptimal(get(shape), box, Standard_False, Standard_False);
        if (box.IsVoid()) {
            throw std::runtime_error("the shape is empty");
        }
        BoundsData out{};
        box.Get(out.xmin, out.ymin, out.zmin, out.xmax, out.ymax, out.zmax);
        return out;
    });
}

namespace {

// The edges of `edges` (a compound from hidden line removal, in the view's frame) as
// polylines of (x, y) pairs, each within `deflection` of the edge.
void append_polylines(const TopoDS_Shape& edges, double deflection,
                      rust::Vec<PolylineData>& out) {
    if (edges.IsNull()) {
        return;
    }
    // The edges come out with curves on the view plane only.
    BRepLib::BuildCurves3d(edges);
    for (TopExp_Explorer it(edges, TopAbs_EDGE); it.More(); it.Next()) {
        const TopoDS_Edge& edge = TopoDS::Edge(it.Current());
        if (BRep_Tool::Degenerated(edge)) {
            continue;
        }
        BRepAdaptor_Curve curve(edge);
        PolylineData line{};
        GCPnts_TangentialDeflection points(curve, 0.2, deflection, 2);
        for (int i = 1; i <= points.NbPoints(); ++i) {
            const gp_Pnt p = points.Value(i);
            line.points.push_back(p.X());
            line.points.push_back(p.Y());
        }
        if (line.points.size() >= 4) {
            out.push_back(std::move(line));
        }
    }
}

} // namespace

ProjectionData Session::project_edges(rust::Slice<const std::uint64_t> shapes,
                                      const PlaneData& view, double deflection) const {
    return guarded("project_edges", [&] {
        BRep_Builder builder;
        TopoDS_Compound all;
        builder.MakeCompound(all);
        for (const std::uint64_t shape : shapes) {
            builder.Add(all, get(shape));
        }
        // The eye looks along -normal: the projector's main direction points to it.
        const gp_Ax2 frame(gp_Pnt(view.ox, view.oy, view.oz), gp_Dir(view.nx, view.ny, view.nz),
                           gp_Dir(view.xx, view.xy, view.xz));
        Handle(HLRBRep_Algo) algo = new HLRBRep_Algo();
        algo->Add(all);
        algo->Projector(HLRAlgo_Projector(frame));
        algo->Update();
        algo->Hide();
        HLRBRep_HLRToShape extract(algo);
        ProjectionData out{};
        // Sharp edges, smooth (tangent) edges and the outlines of curved faces.
        append_polylines(extract.VCompound(), deflection, out.visible);
        append_polylines(extract.Rg1LineVCompound(), deflection, out.visible);
        append_polylines(extract.OutLineVCompound(), deflection, out.visible);
        append_polylines(extract.HCompound(), deflection, out.hidden);
        append_polylines(extract.Rg1LineHCompound(), deflection, out.hidden);
        append_polylines(extract.OutLineHCompound(), deflection, out.hidden);
        return out;
    });
}

namespace {

// Part of a shape: the whole of it (kind 0), or its face (1), edge (2) or vertex (3) at
// `index` in the order `topology` lists them.
TopoDS_Shape sub_shape(const TopoDS_Shape& shape, std::uint8_t kind, std::uint32_t index) {
    if (kind == 0) {
        return shape;
    }
    if (kind > 3) {
        throw std::invalid_argument("unknown kind of sub-shape");
    }
    const TopAbs_ShapeEnum type = kind == 1 ? TopAbs_FACE : kind == 2 ? TopAbs_EDGE : TopAbs_VERTEX;
    TopTools_IndexedMapOfShape map;
    TopExp::MapShapes(shape, type, map);
    if (index >= static_cast<std::uint32_t>(map.Extent())) {
        throw std::out_of_range("no such face, edge or vertex");
    }
    return map(static_cast<int>(index) + 1);
}

} // namespace

DistanceData Session::distance(std::uint64_t a, std::uint8_t a_kind, std::uint32_t a_index,
                               std::uint64_t b, std::uint8_t b_kind,
                               std::uint32_t b_index) const {
    return guarded("distance", [&] {
        const TopoDS_Shape first = sub_shape(get(a), a_kind, a_index);
        const TopoDS_Shape second = sub_shape(get(b), b_kind, b_index);
        BRepExtrema_DistShapeShape extrema(first, second);
        if (!extrema.IsDone() || extrema.NbSolution() < 1) {
            throw std::runtime_error("the distance could not be measured");
        }
        const gp_Pnt pa = extrema.PointOnShape1(1);
        const gp_Pnt pb = extrema.PointOnShape2(1);
        DistanceData out{};
        out.distance = extrema.Value();
        out.ax = pa.X();
        out.ay = pa.Y();
        out.az = pa.Z();
        out.bx = pb.X();
        out.by = pb.Y();
        out.bz = pb.Z();
        return out;
    });
}

EdgeTangentData Session::edge_tangent(std::uint64_t shape, std::uint32_t edge, double x,
                                      double y, double z) const {
    return guarded("edge_tangent", [&] {
        const TopoDS_Edge e = TopoDS::Edge(sub_shape(get(shape), 2, edge));
        if (BRep_Tool::Degenerated(e)) {
            throw std::runtime_error("the edge has no length");
        }
        // The parameter of the point of the edge nearest the one given: inside the edge, or
        // at one of its ends.
        const TopoDS_Vertex near = BRepBuilderAPI_MakeVertex(gp_Pnt(x, y, z)).Vertex();
        BRepExtrema_DistShapeShape extrema(near, e);
        if (!extrema.IsDone() || extrema.NbSolution() < 1) {
            throw std::runtime_error("the point of the edge nearest the point was not found");
        }
        double t = 0.0;
        if (extrema.SupportTypeShape2(1) == BRepExtrema_IsOnEdge) {
            extrema.ParOnEdgeS2(1, t);
        } else {
            t = BRep_Tool::Parameter(TopoDS::Vertex(extrema.SupportOnShape2(1)), e);
        }
        const BRepAdaptor_Curve curve(e);
        gp_Pnt p;
        gp_Vec d1;
        curve.D1(t, p, d1);
        if (d1.Magnitude() < 1e-12) {
            throw std::runtime_error("the edge has no direction at that point");
        }
        d1.Normalize();
        EdgeTangentData out{};
        out.x = p.X();
        out.y = p.Y();
        out.z = p.Z();
        out.tx = d1.X();
        out.ty = d1.Y();
        out.tz = d1.Z();
        return out;
    });
}

namespace {

void put_xyz(std::array<double, 3>& out, double x, double y, double z) {
    out[0] = x;
    out[1] = y;
    out[2] = z;
}

// A B-spline as the shim's NURBS: non-periodic, so that its knots are clamped, and with its
// multiplicities written out.
void put_nurbs(EdgeCurveData& out, Handle(Geom_BSplineCurve) curve, bool exact) {
    if (curve->IsPeriodic()) {
        curve = Handle(Geom_BSplineCurve)::DownCast(curve->Copy());
        curve->SetNotPeriodic();
    }
    out.kind = 3;
    out.exact = exact;
    out.degree = static_cast<std::uint32_t>(curve->Degree());
    for (int i = 1; i <= curve->NbPoles(); ++i) {
        const gp_Pnt p = curve->Pole(i);
        out.poles.push_back(p.X());
        out.poles.push_back(p.Y());
        out.poles.push_back(p.Z());
        out.weights.push_back(curve->Weight(i));
    }
    for (int i = 1; i <= curve->NbKnots(); ++i) {
        for (int k = 0; k < curve->Multiplicity(i); ++k) {
            out.knots.push_back(curve->Knot(i));
        }
    }
}

} // namespace

EdgeCurveData Session::edge_curve(std::uint64_t shape, std::uint32_t edge) const {
    return guarded("edge_curve", [&] {
        const TopoDS_Edge e = TopoDS::Edge(sub_shape(get(shape), 2, edge));
        EdgeCurveData out{};
        if (BRep_Tool::Degenerated(e)) {
            return out;
        }
        // The adaptor carries the edge's placement: what it hands out is where the edge is.
        const BRepAdaptor_Curve curve(e);
        const double first = curve.FirstParameter();
        const double last = curve.LastParameter();
        switch (curve.GetType()) {
        case GeomAbs_Line: {
            const gp_Pnt a = curve.Value(first);
            const gp_Pnt b = curve.Value(last);
            out.kind = 1;
            put_xyz(out.a, a.X(), a.Y(), a.Z());
            put_xyz(out.b, b.X(), b.Y(), b.Z());
            return out;
        }
        case GeomAbs_Circle:
        case GeomAbs_Ellipse: {
            const bool circle = curve.GetType() == GeomAbs_Circle;
            const gp_Ax2 axes = circle ? curve.Circle().Position() : curve.Ellipse().Position();
            out.kind = 2;
            out.major = circle ? curve.Circle().Radius() : curve.Ellipse().MajorRadius();
            out.minor = circle ? curve.Circle().Radius() : curve.Ellipse().MinorRadius();
            const gp_Pnt o = axes.Location();
            put_xyz(out.a, o.X(), o.Y(), o.Z());
            put_xyz(out.x, axes.XDirection().X(), axes.XDirection().Y(), axes.XDirection().Z());
            put_xyz(out.y, axes.YDirection().X(), axes.YDirection().Y(), axes.YDirection().Z());
            out.start = first;
            out.end = last;
            return out;
        }
        case GeomAbs_BSplineCurve: {
            Handle(Geom_BSplineCurve) b = Handle(Geom_BSplineCurve)::DownCast(curve.BSpline()->Copy());
            if (first > b->FirstParameter() || last < b->LastParameter()) {
                b->Segment(first, last);
            }
            put_nurbs(out, b, true);
            return out;
        }
        case GeomAbs_BezierCurve: {
            const Handle(Geom_Curve) trimmed = new Geom_TrimmedCurve(curve.Bezier(), first, last);
            put_nurbs(out, GeomConvert::CurveToBSplineCurve(trimmed), true);
            return out;
        }
        case GeomAbs_Parabola:
        case GeomAbs_Hyperbola: {
            const Handle(Geom_Curve) conic =
                curve.GetType() == GeomAbs_Parabola
                    ? Handle(Geom_Curve)(new Geom_Parabola(curve.Parabola()))
                    : Handle(Geom_Curve)(new Geom_Hyperbola(curve.Hyperbola()));
            const Handle(Geom_Curve) trimmed = new Geom_TrimmedCurve(conic, first, last);
            put_nurbs(out, GeomConvert::CurveToBSplineCurve(trimmed), true);
            return out;
        }
        default: {
            // Offset curves and curves known only on a surface have no exact B-spline form.
            const Handle(BRepAdaptor_Curve) adaptor = new BRepAdaptor_Curve(e);
            GeomConvert_ApproxCurve approx(adaptor, 1e-3, GeomAbs_C2, 100, 9);
            if (!approx.HasResult()) {
                throw std::runtime_error("the edge's curve could not be approximated");
            }
            put_nurbs(out, approx.Curve(), false);
            return out;
        }
        }
    });
}

TopologyCounts Session::topology_counts(std::uint64_t shape) const {
    return guarded("topology_counts", [&] {
        const TopoDS_Shape s = get(shape);
        TopologyCounts counts{};
        counts.solids = count_subshapes(s, TopAbs_SOLID);
        counts.shells = count_subshapes(s, TopAbs_SHELL);
        counts.faces = count_subshapes(s, TopAbs_FACE);
        counts.edges = count_subshapes(s, TopAbs_EDGE);
        counts.vertices = count_subshapes(s, TopAbs_VERTEX);
        return counts;
    });
}

void MeshMonitor::request_stop() const {
    inner.request_stop();
}

MeshProgressData MeshMonitor::progress() const {
    MeshProgressData out;
    out.task = rust::String(inner.task());
    out.percent = inner.percent();
    return out;
}

std::unique_ptr<MeshMonitor> new_mesh_monitor() {
    return std::make_unique<MeshMonitor>();
}

VolumeMeshData Session::volume_mesh(std::uint64_t shape, const VolumeMeshOptionsData& options,
                                    const MeshMonitor& monitor) const {
    return guarded("volume_mesh", [&]() -> VolumeMeshData {
#ifndef OXYDE_NETGEN
        (void)shape;
        (void)options;
        (void)monitor;
        throw std::runtime_error("this build of Oxyde has no Netgen");
#else
        const TopoDS_Shape s = get(shape);
        TopTools_IndexedMapOfShape solids;
        TopExp::MapShapes(s, TopAbs_SOLID, solids);
        if (solids.Extent() != 1) {
            throw std::runtime_error("a volume mesh is made of one solid, this shape has " +
                                     std::to_string(solids.Extent()));
        }

        netgen_bridge::Options o;
        o.max_size = options.max_size;
        o.min_size = options.min_size;
        o.grading = options.grading;
        o.curvature_safety = options.curvature_safety;
        o.segments_per_edge = options.segments_per_edge;
        o.second_order = options.second_order;
        o.optimize_steps = static_cast<int>(options.optimize_steps);
        netgen_bridge::Result mesh = netgen_bridge::mesh_solid(solids(1), o, monitor.inner);

        // Netgen numbers the faces its own way: name each by its index in the shape's
        // topology, which is what persistent face names resolve to.
        TopTools_IndexedMapOfShape faces;
        TopExp::MapShapes(s, TopAbs_FACE, faces);
        std::vector<std::uint32_t> face_index;
        face_index.reserve(mesh.faces.size());
        for (const TopoDS_Shape& face : mesh.faces) {
            const int k = faces.FindIndex(face);
            if (k < 1) {
                throw std::runtime_error("Netgen meshed a face that is not the shape's");
            }
            face_index.push_back(static_cast<std::uint32_t>(k - 1));
        }

        VolumeMeshData out;
        out.nodes.reserve(mesh.nodes.size());
        for (const double v : mesh.nodes) {
            out.nodes.push_back(v);
        }
        out.nodes_per_tet = mesh.nodes_per_tet;
        out.tets.reserve(mesh.tets.size());
        for (const std::uint32_t n : mesh.tets) {
            out.tets.push_back(n);
        }
        out.nodes_per_triangle = mesh.nodes_per_triangle;
        out.triangles.reserve(mesh.triangles.size());
        for (const std::uint32_t n : mesh.triangles) {
            out.triangles.push_back(n);
        }
        out.triangle_faces.reserve(mesh.triangle_faces.size());
        for (const std::uint32_t f : mesh.triangle_faces) {
            out.triangle_faces.push_back(face_index.at(f));
        }
        return out;
#endif
    });
}

void Session::export_step(rust::Slice<const std::uint64_t> shapes,
                          rust::Slice<const StepShapeColors> colors,
                          rust::Slice<const StepMaterialData> materials, rust::Str path) const {
    guarded("export_step", [&] {
        const std::lock_guard<std::mutex> lock(step_mutex());
        if (shapes.empty()) {
            throw std::invalid_argument("no shapes to export");
        }
        if (!colors.empty() && colors.size() != shapes.size()) {
            throw std::invalid_argument("colours do not match the shapes");
        }
        if (!materials.empty() && materials.size() != shapes.size()) {
            throw std::invalid_argument("materials do not match the shapes");
        }
        const std::vector<StepMaterialData> material_list(materials.begin(), materials.end());
        std::vector<TopoDS_Shape> list;
        std::vector<TopTools_IndexedMapOfShape> solid_maps(shapes.size());
        std::vector<TopTools_IndexedMapOfShape> face_maps(shapes.size());
        for (std::size_t i = 0; i < shapes.size(); ++i) {
            list.push_back(get(shapes[i]));
            TopExp::MapShapes(list.back(), TopAbs_SOLID, solid_maps[i]);
            TopExp::MapShapes(list.back(), TopAbs_FACE, face_maps[i]);
        }
        // Colours are given by index in each shape's own solids and faces, as `topology`
        // numbers them.
        const ColorOf color_of = [&](std::size_t i, const TopoDS_Shape& sub,
                                     Quantity_ColorRGBA& out) {
            if (colors.empty()) {
                return false;
            }
            const StepShapeColors& shape_colors = colors[i];
            const StepColorData* data = nullptr;
            if (sub.ShapeType() == TopAbs_SOLID) {
                const int k = solid_maps[i].FindIndex(sub);
                if (k >= 1 && static_cast<std::size_t>(k) <= shape_colors.solids.size()) {
                    data = &shape_colors.solids[static_cast<std::size_t>(k - 1)];
                }
            } else if (sub.ShapeType() == TopAbs_FACE) {
                const int k = face_maps[i].FindIndex(sub);
                if (k >= 1 && static_cast<std::size_t>(k) <= shape_colors.faces.size()) {
                    data = &shape_colors.faces[static_cast<std::size_t>(k - 1)];
                }
            }
            if (data == nullptr || !data->present) {
                return false;
            }
            out = rgba_of(*data);
            return true;
        };
        // OCCT interprets file names as UTF-8 on Windows.
        const std::string file(path);
        with_colored_document(list, color_of, material_list, [&](const Handle(TDocStd_Document)& doc) {
            STEPCAFControl_Writer writer;
            writer.SetColorMode(true);
            writer.SetMaterialMode(true);
            if (!writer.Transfer(doc, STEPControl_AsIs)) {
                throw std::runtime_error("transfer of the shapes failed");
            }
            if (writer.Write(file.c_str()) != IFSelect_RetDone) {
                throw std::runtime_error("could not write " + file);
            }
        });
    });
}

void Session::export_iges(rust::Slice<const std::uint64_t> shapes, rust::Str path) const {
    guarded("export_iges", [&] {
        // The IGES translator shares its global settings with the STEP one: same lock.
        const std::lock_guard<std::mutex> lock(step_mutex());
        if (shapes.empty()) {
            throw std::invalid_argument("no shapes to export");
        }
        IGESControl_Controller::Init();
        // Millimetres, and solids as B-rep (manifold solid B-rep entities, type 186) rather
        // than loose trimmed surfaces, which every reader that knows IGES 5.3 takes.
        IGESControl_Writer writer("MM", 1);
        for (const std::uint64_t id : shapes) {
            if (!writer.AddShape(get(id))) {
                throw std::runtime_error("a shape could not be translated to IGES");
            }
        }
        writer.ComputeModel();
        const std::string file(path);
        if (!writer.Write(file.c_str())) {
            throw std::runtime_error("could not write " + file);
        }
    });
}

StepImportData Session::import_step(rust::Slice<const std::uint8_t> data) {
    return guarded("import_step", [&] {
        const std::lock_guard<std::mutex> lock(step_mutex());
        std::istringstream stream(
            std::string(reinterpret_cast<const char*>(data.data()), data.size()));
        XcafDocument doc;
        STEPCAFControl_Reader reader;
        reader.SetColorMode(true);
        reader.SetNameMode(false);
        reader.SetMatMode(true);
        if (reader.ChangeReader().ReadStream("import.step", stream) != IFSelect_RetDone) {
            throw std::runtime_error("not a readable STEP file");
        }
        if (!reader.Transfer(doc.handle())) {
            throw std::runtime_error("could not transfer the STEP file");
        }
        TDF_LabelSequence roots;
        doc.shapes()->GetFreeShapes(roots);
        TopoDS_Compound all;
        BRep_Builder builder;
        builder.MakeCompound(all);
        bool any = false;
        for (int i = 1; i <= roots.Length(); ++i) {
            const TopoDS_Shape shape = XCAFDoc_ShapeTool::GetShape(roots.Value(i));
            if (!shape.IsNull()) {
                builder.Add(all, shape);
                any = true;
            }
        }
        if (!any) {
            throw std::runtime_error("the STEP file holds no geometry");
        }
        TopTools_DataMapOfShapeShape origin;
        const TopoDS_Shape result = solid_body(all, &origin);
        if (result.IsNull()) {
            throw std::runtime_error("the STEP file has no solid body (open surfaces only)");
        }
        StepImportData out{};
        out.colors = colors_of(result, doc.colors(), origin);
        // The material of the first product that names one: a file with several solids
        // of different materials becomes one body here, which has one material.
        out.material = no_material();
        for (int i = 1; i <= roots.Length() && !out.material.present; ++i) {
            out.material = material_of(roots.Value(i));
        }
        out.shape = insert(result);
        return out;
    });
}

StepAssemblyData Session::read_step_assembly(rust::Slice<const std::uint8_t> data) {
    return guarded("read_step_assembly", [&] {
        const std::lock_guard<std::mutex> lock(step_mutex());
        std::istringstream stream(
            std::string(reinterpret_cast<const char*>(data.data()), data.size()));
        XcafDocument doc;
        STEPCAFControl_Reader reader;
        reader.SetNameMode(true);
        reader.SetColorMode(true);
        reader.SetMatMode(true);
        if (reader.ChangeReader().ReadStream("import.step", stream) != IFSelect_RetDone) {
            throw std::runtime_error("not a readable STEP file");
        }
        if (!reader.Transfer(doc.handle())) {
            throw std::runtime_error("could not transfer the STEP file");
        }
        TDF_LabelSequence roots;
        doc.shapes()->GetFreeShapes(roots);
        if (roots.Length() == 0) {
            throw std::runtime_error("the STEP file holds no geometry");
        }

        StepAssemblyData out{};
        StepTreeBuilder builder(out, doc.colors());
        if (roots.Length() == 1) {
            out.root = builder.node(roots.Value(1));
        } else {
            // Several top-level products: an unnamed assembly holds them.
            StepNodeData top{};
            top.is_assembly = true;
            for (int i = 1; i <= roots.Length(); ++i) {
                const std::uint32_t child = builder.node(roots.Value(i));
                top.instances.push_back(instance_data(child, label_name(roots.Value(i)), gp_Trsf()));
            }
            out.root = static_cast<std::uint32_t>(out.nodes.size());
            out.nodes.push_back(std::move(top));
        }
        return out;
    });
}

std::unique_ptr<Session> new_session() {
    return std::make_unique<Session>();
}

rust::String occt_version() {
    return rust::String(OCC_VERSION_COMPLETE);
}

bool has_netgen() {
#ifdef OXYDE_NETGEN
    return true;
#else
    return false;
#endif
}

rust::String netgen_version() {
#ifdef OXYDE_NETGEN
    return rust::String(netgen_bridge::version());
#else
    return rust::String();
#endif
}

} // namespace oxyde::occt
