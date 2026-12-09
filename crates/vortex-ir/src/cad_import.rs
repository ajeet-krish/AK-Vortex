use crate::geometry::{GeometryEntity, GeometryKind, MeshFormat, Point2, Point3};

/// Ceiling on untrusted input accepted by the parsers, so a hostile file
/// cannot exhaust memory before any structural check runs.
const MAX_INPUT_BYTES: usize = 64 * 1024 * 1024;

#[derive(Debug, Clone, PartialEq)]
pub struct ImportedGeometry {
    pub name: String,
    pub format: MeshFormat,
    pub triangles: Vec<[Point3; 3]>,
    pub contour_2d: Vec<Point2>,
    pub bounds_min: Point3,
    pub bounds_max: Point3,
}

impl ImportedGeometry {
    /// Normalizes the imported geometry so it fits inside a centered box of the domain.
    pub fn to_geometry_entity(
        &self,
        id: String,
        domain_lx: f64,
        domain_ly: f64,
    ) -> GeometryEntity {
        let mut pts = if !self.contour_2d.is_empty() {
            self.contour_2d.clone()
        } else {
            vec![
                Point2::new(self.bounds_min.x, self.bounds_min.y),
                Point2::new(self.bounds_max.x, self.bounds_min.y),
                Point2::new(self.bounds_max.x, self.bounds_max.y),
                Point2::new(self.bounds_min.x, self.bounds_max.y),
            ]
        };

        let mut min_x = f64::INFINITY;
        let mut max_x = f64::NEG_INFINITY;
        let mut min_y = f64::INFINITY;
        let mut max_y = f64::NEG_INFINITY;
        for p in &pts {
            min_x = min_x.min(p.x);
            max_x = max_x.max(p.x);
            min_y = min_y.min(p.y);
            max_y = max_y.max(p.y);
        }

        let span_x = (max_x - min_x).max(1e-6);
        let span_y = (max_y - min_y).max(1e-6);
        let target_span = (domain_ly * 0.25).min(domain_lx * 0.25);
        let scale = target_span / span_x.max(span_y);
        let cx = domain_lx * 0.30;
        let cy = domain_ly * 0.50;
        let src_cx = 0.5 * (min_x + max_x);
        let src_cy = 0.5 * (min_y + max_y);

        for p in &mut pts {
            p.x = cx + (p.x - src_cx) * scale;
            p.y = cy + (p.y - src_cy) * scale;
        }

        GeometryEntity {
            id,
            name: self.name.clone(),
            visible: true,
            kind: GeometryKind::Polygon { points: pts },
        }
    }
}

fn compute_bounds_3d(pts: &[Point3]) -> (Point3, Point3) {
    let mut min = Point3::new(f64::INFINITY, f64::INFINITY, f64::INFINITY);
    let mut max = Point3::new(f64::NEG_INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY);
    for p in pts {
        min.x = min.x.min(p.x);
        min.y = min.y.min(p.y);
        min.z = min.z.min(p.z);
        max.x = max.x.max(p.x);
        max.y = max.y.max(p.y);
        max.z = max.z.max(p.z);
    }
    if !min.x.is_finite() {
        return (Point3::new(0.0, 0.0, 0.0), Point3::new(1.0, 1.0, 0.0));
    }
    (min, max)
}

fn convex_hull_2d(mut pts: Vec<Point2>) -> Vec<Point2> {
    if pts.len() <= 3 {
        return pts;
    }
    pts.sort_by(|a, b| {
        a.x.partial_cmp(&b.x)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| a.y.partial_cmp(&b.y).unwrap_or(std::cmp::Ordering::Equal))
    });
    pts.dedup_by(|a, b| (a.x - b.x).abs() < 1e-9 && (a.y - b.y).abs() < 1e-9);
    if pts.len() <= 3 {
        return pts;
    }

    let cross = |o: Point2, a: Point2, b: Point2| -> f64 {
        (a.x - o.x) * (b.y - o.y) - (a.y - o.y) * (b.x - o.x)
    };

    let mut lower = Vec::new();
    for &p in &pts {
        while lower.len() >= 2 && cross(lower[lower.len() - 2], lower[lower.len() - 1], p) <= 0.0 {
            lower.pop();
        }
        lower.push(p);
    }
    let mut upper = Vec::new();
    for &p in pts.iter().rev() {
        while upper.len() >= 2 && cross(upper[upper.len() - 2], upper[upper.len() - 1], p) <= 0.0 {
            upper.pop();
        }
        upper.push(p);
    }
    lower.pop();
    upper.pop();
    lower.extend(upper);
    lower
}

pub fn parse_stl_bytes(name: &str, bytes: &[u8]) -> Result<ImportedGeometry, String> {
    if bytes.len() > MAX_INPUT_BYTES {
        return Err(format!(
            "STL input of {} bytes exceeds the {} byte limit",
            bytes.len(),
            MAX_INPUT_BYTES
        ));
    }

    let is_ascii = bytes.starts_with(b"solid")
        && std::str::from_utf8(&bytes[..bytes.len().min(512)])
            .map(|s| s.contains("facet"))
            .unwrap_or(false);

    let mut triangles = Vec::new();
    let mut all_pts = Vec::new();

    if is_ascii {
        let text = std::str::from_utf8(bytes).map_err(|e| format!("Invalid UTF-8 STL: {e}"))?;
        let mut current = Vec::with_capacity(3);
        for line in text.lines() {
            let trimmed = line.trim();
            if let Some(rest) = trimmed.strip_prefix("vertex") {
                let coords: Vec<f64> = rest
                    .split_whitespace()
                    .filter_map(|t| t.parse::<f64>().ok())
                    .collect();
                if coords.len() >= 3 {
                    let pt = Point3::new(coords[0], coords[1], coords[2]);
                    all_pts.push(pt);
                    current.push(pt);
                    if current.len() == 3 {
                        triangles.push([current[0], current[1], current[2]]);
                        current.clear();
                    }
                }
            }
        }
    } else {
        if bytes.len() < 84 {
            return Err("Binary STL too short (< 84 bytes)".to_string());
        }
        let tri_count = u32::from_le_bytes([bytes[80], bytes[81], bytes[82], bytes[83]]) as usize;
        let expected = 84_usize
            .checked_add(tri_count.checked_mul(50).ok_or("STL triangle count overflows")?)
            .ok_or("STL triangle count overflows")?;
        if bytes.len() < expected {
            return Err(format!(
                "Binary STL truncated: expected {} bytes, got {}",
                expected,
                bytes.len()
            ));
        }
        for i in 0..tri_count {
            let off = 84 + i * 50 + 12; // skip normal (12 bytes)
            let read_pt = |o: usize| -> Point3 {
                let x = f32::from_le_bytes([bytes[o], bytes[o + 1], bytes[o + 2], bytes[o + 3]]) as f64;
                let y = f32::from_le_bytes([bytes[o + 4], bytes[o + 5], bytes[o + 6], bytes[o + 7]]) as f64;
                let z = f32::from_le_bytes([bytes[o + 8], bytes[o + 9], bytes[o + 10], bytes[o + 11]]) as f64;
                Point3::new(x, y, z)
            };
            let p0 = read_pt(off);
            let p1 = read_pt(off + 12);
            let p2 = read_pt(off + 24);
            all_pts.extend([p0, p1, p2]);
            triangles.push([p0, p1, p2]);
        }
    }

    if triangles.is_empty() {
        return Err("No triangles found in STL".to_string());
    }

    let (bounds_min, bounds_max) = compute_bounds_3d(&all_pts);
    let contour_2d = convex_hull_2d(all_pts.iter().map(|p| Point2::new(p.x, p.y)).collect());

    Ok(ImportedGeometry {
        name: name.to_string(),
        format: MeshFormat::Stl,
        triangles,
        contour_2d,
        bounds_min,
        bounds_max,
    })
}

pub fn parse_svg_str(name: &str, svg: &str) -> Result<ImportedGeometry, String> {
    if svg.len() > MAX_INPUT_BYTES {
        return Err(format!(
            "SVG input of {} bytes exceeds the {} byte limit",
            svg.len(),
            MAX_INPUT_BYTES
        ));
    }

    let mut contour_2d = Vec::new();

    if let Some(poly_pos) = svg.find("<polygon") {
        let slice = &svg[poly_pos..];
        if let Some(pts_pos) = slice.find("points=\"") {
            let after = &slice[pts_pos + 8..];
            if let Some(end) = after.find('"') {
                let raw = &after[..end];
                for pair in raw.split_whitespace() {
                    let mut nums = pair.split(',').filter_map(|v| v.trim().parse::<f64>().ok());
                    if let (Some(x), Some(y)) = (nums.next(), nums.next()) {
                        contour_2d.push(Point2::new(x, y));
                    }
                }
            }
        }
    } else if let Some(rect_pos) = svg.find("<rect") {
        let slice = &svg[rect_pos..];
        let x = extract_xml_attr_f64(slice, "x").unwrap_or(0.0);
        let y = extract_xml_attr_f64(slice, "y").unwrap_or(0.0);
        let w = extract_xml_attr_f64(slice, "width").unwrap_or(10.0);
        let h = extract_xml_attr_f64(slice, "height").unwrap_or(10.0);
        contour_2d.extend([
            Point2::new(x, y),
            Point2::new(x + w, y),
            Point2::new(x + w, y + h),
            Point2::new(x, y + h),
        ]);
    } else if let Some(circ_pos) = svg.find("<circle") {
        let slice = &svg[circ_pos..];
        let cx = extract_xml_attr_f64(slice, "cx").unwrap_or(0.0);
        let cy = extract_xml_attr_f64(slice, "cy").unwrap_or(0.0);
        let r = extract_xml_attr_f64(slice, "r").unwrap_or(10.0);
        for i in 0..24 {
            let a = (i as f64) * std::f64::consts::TAU / 24.0;
            contour_2d.push(Point2::new(cx + r * a.cos(), cy + r * a.sin()));
        }
    }

    if contour_2d.is_empty() {
        return Err("No supported <polygon>, <rect>, or <circle> found in SVG".to_string());
    }

    let pts3: Vec<Point3> = contour_2d.iter().map(|p| Point3::new(p.x, p.y, 0.0)).collect();
    let (bounds_min, bounds_max) = compute_bounds_3d(&pts3);

    Ok(ImportedGeometry {
        name: name.to_string(),
        format: MeshFormat::Svg,
        triangles: vec![],
        contour_2d,
        bounds_min,
        bounds_max,
    })
}

fn extract_xml_attr_f64(tag_slice: &str, attr: &str) -> Option<f64> {
    let needle = format!("{attr}=\"");
    let pos = tag_slice.find(&needle)?;
    let rest = &tag_slice[pos + needle.len()..];
    let end = rest.find('"')?;
    rest[..end].trim().parse::<f64>().ok()
}

pub fn parse_dxf_str(name: &str, dxf: &str) -> Result<ImportedGeometry, String> {
    if dxf.len() > MAX_INPUT_BYTES {
        return Err(format!(
            "DXF input of {} bytes exceeds the {} byte limit",
            dxf.len(),
            MAX_INPUT_BYTES
        ));
    }

    let lines: Vec<&str> = dxf.lines().map(|l| l.trim()).collect();
    let mut contour_2d = Vec::new();
    let mut i = 0;

    while i + 1 < lines.len() {
        if lines[i] == "0" && (lines[i + 1] == "LWPOLYLINE" || lines[i + 1] == "LINE") {
            let mut j = i + 2;
            let mut cur_x: Option<f64> = None;
            while j + 1 < lines.len() && lines[j] != "0" {
                let code = lines[j];
                let val = lines[j + 1];
                if code == "10" || code == "11" {
                    cur_x = val.parse::<f64>().ok();
                } else if (code == "20" || code == "21") && cur_x.is_some() {
                    if let (Some(x), Ok(y)) = (cur_x.take(), val.parse::<f64>()) {
                        contour_2d.push(Point2::new(x, y));
                    }
                }
                j += 2;
            }
            i = j;
            continue;
        } else if lines[i] == "0" && lines[i + 1] == "CIRCLE" {
            let mut j = i + 2;
            let mut cx = 0.0;
            let mut cy = 0.0;
            let mut r = 1.0;
            while j + 1 < lines.len() && lines[j] != "0" {
                match lines[j] {
                    "10" => cx = lines[j + 1].parse().unwrap_or(cx),
                    "20" => cy = lines[j + 1].parse().unwrap_or(cy),
                    "40" => r = lines[j + 1].parse().unwrap_or(r),
                    _ => {}
                }
                j += 2;
            }
            for k in 0..24 {
                let a = (k as f64) * std::f64::consts::TAU / 24.0;
                contour_2d.push(Point2::new(cx + r * a.cos(), cy + r * a.sin()));
            }
            i = j;
            continue;
        }
        i += 1;
    }

    if contour_2d.is_empty() {
        return Err("No supported CIRCLE/LWPOLYLINE/LINE entities found in DXF".to_string());
    }

    let pts3: Vec<Point3> = contour_2d.iter().map(|p| Point3::new(p.x, p.y, 0.0)).collect();
    let (bounds_min, bounds_max) = compute_bounds_3d(&pts3);

    Ok(ImportedGeometry {
        name: name.to_string(),
        format: MeshFormat::Dxf,
        triangles: vec![],
        contour_2d,
        bounds_min,
        bounds_max,
    })
}

pub fn parse_step_str(name: &str, step: &str) -> Result<ImportedGeometry, String> {
    if step.len() > MAX_INPUT_BYTES {
        return Err(format!(
            "STEP input of {} bytes exceeds the {} byte limit",
            step.len(),
            MAX_INPUT_BYTES
        ));
    }

    let mut pts3 = Vec::new();

    for line in step.lines() {
        if let Some(pos) = line.find("CARTESIAN_POINT") {
            let slice = &line[pos..];
            if let (Some(open), Some(close)) = (slice.rfind('('), slice.rfind(')')) {
                if close > open {
                    let coords: Vec<f64> = slice[open + 1..close]
                        .split(',')
                        .filter_map(|s| s.trim().parse::<f64>().ok())
                        .collect();
                    if coords.len() >= 2 {
                        let z = coords.get(2).copied().unwrap_or(0.0);
                        pts3.push(Point3::new(coords[0], coords[1], z));
                    }
                }
            }
        }
    }

    if pts3.is_empty() {
        return Err("No CARTESIAN_POINT entities found in STEP file".to_string());
    }

    let (bounds_min, bounds_max) = compute_bounds_3d(&pts3);
    let contour_2d = convex_hull_2d(pts3.iter().map(|p| Point2::new(p.x, p.y)).collect());

    Ok(ImportedGeometry {
        name: name.to_string(),
        format: MeshFormat::Step,
        triangles: vec![],
        contour_2d,
        bounds_min,
        bounds_max,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_ascii_and_binary_stl() {
        let ascii = b"solid wedge\n\
            facet normal 0 0 1\n outer loop\n\
            vertex 0.0 0.0 0.0\n vertex 1.0 0.0 0.0\n vertex 0.0 1.0 0.0\n\
            endloop\n endfacet\nendsolid wedge\n";
        let g = parse_stl_bytes("wedge", ascii).expect("ascii stl");
        assert_eq!(g.triangles.len(), 1);
        assert_eq!(g.contour_2d.len(), 3);

        // Minimal 1-triangle binary STL
        let mut bin = vec![0u8; 84 + 50];
        bin[80..84].copy_from_slice(&1u32.to_le_bytes());
        let off = 84 + 12;
        bin[off + 12..off + 16].copy_from_slice(&1.0f32.to_le_bytes());
        bin[off + 28..off + 32].copy_from_slice(&1.0f32.to_le_bytes());
        let gb = parse_stl_bytes("bin_tri", &bin).expect("binary stl");
        assert_eq!(gb.triangles.len(), 1);
    }

    #[test]
    fn parses_svg_dxf_and_step() {
        let svg = r#"<svg><polygon points="0,0 10,0 10,5 0,5"/></svg>"#;
        let g_svg = parse_svg_str("box", svg).expect("svg");
        assert_eq!(g_svg.contour_2d.len(), 4);

        let dxf = "0\nSECTION\n2\nENTITIES\n0\nCIRCLE\n10\n5.0\n20\n5.0\n40\n2.0\n0\nENDSEC\n";
        let g_dxf = parse_dxf_str("disc", dxf).expect("dxf");
        assert_eq!(g_dxf.contour_2d.len(), 24);

        let step = "ISO-10303-21;\n#10=CARTESIAN_POINT('',(0.0,0.0,0.0));\n#11=CARTESIAN_POINT('',(2.0,0.0,0.0));\n#12=CARTESIAN_POINT('',(1.0,1.0,0.0));\n";
        let g_step = parse_step_str("part", step).expect("step");
        assert_eq!(g_step.contour_2d.len(), 3);
        let ent = g_step.to_geometry_entity("step-1".into(), 2.5, 1.0);
        assert!(matches!(ent.kind, GeometryKind::Polygon { .. }));
    }

    #[test]
    fn rejects_enormous_binary_stl_triangle_count() {
        let mut bin = vec![0u8; 84];
        bin[80..84].copy_from_slice(&u32::MAX.to_le_bytes());
        let err = parse_stl_bytes("huge_count", &bin).expect_err("enormous tri count must be rejected");
        assert!(!err.is_empty());
    }

    #[test]
    fn rejects_input_over_size_limit() {
        let oversized = vec![0u8; MAX_INPUT_BYTES + 1];
        let err = parse_stl_bytes("oversized", &oversized).expect_err("oversized STL must be rejected");
        assert!(err.contains(&MAX_INPUT_BYTES.to_string()));

        let oversized_svg = " ".repeat(MAX_INPUT_BYTES + 1);
        let err = parse_svg_str("oversized", &oversized_svg)
            .expect_err("oversized SVG must be rejected");
        assert!(err.contains(&MAX_INPUT_BYTES.to_string()));
    }
}
