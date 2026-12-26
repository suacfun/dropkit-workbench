use dropkit_engine::{
    Code,
    control::Control,
    execute::execute,
    model::*,
    pdf::{self, Options},
    registry::{Action, Action::*, Step},
};
use lopdf::{Document, Object, Stream, dictionary};
use std::{
    fs,
    path::{Path, PathBuf},
};

fn make(p: &Path, n: usize, sign: bool, password: bool) {
    let mut d = Document::with_version("1.7");
    let pages = d.new_object_id();
    let font =
        d.add_object(dictionary! {"Type"=>"Font","Subtype"=>"Type1","BaseFont"=>"Helvetica"});
    let mut ids = vec![];
    for i in 1..=n {
        let s = d.add_object(Stream::new(
            dictionary! {},
            format!("BT /F 14 Tf 10 200 Td (Page {i}) Tj ET").into_bytes(),
        ));
        let id = d.add_object(dictionary! {"Type"=>"Page","Parent"=>pages,"Contents"=>s});
        ids.push(Object::Reference(id));
    }
    d.objects.insert(pages,Object::Dictionary(dictionary!{"Type"=>"Pages","Count"=>n as i64,"Kids"=>ids,"MediaBox"=>vec![0.into(),0.into(),400.into(),500.into()],"Resources"=>dictionary!{"Font"=>dictionary!{"F"=>font}}}));
    let root = d.add_object(dictionary! {"Type"=>"Catalog","Pages"=>pages});
    d.trailer.set("Root", root);
    if sign {
        let sig = d.add_object(dictionary! {"Type"=>"Sig","ByteRange"=>vec![0.into(),34.into()]});
        d.trailer.set("Check", sig);
    }
    if password {
        let id = Object::string_literal("0123456789abcdef");
        d.trailer.set("ID", vec![id.clone(), id]);
        let enc = lopdf::EncryptionVersion::V2 {
            document: &d,
            owner_password: "owner-fixture",
            user_password: "test-access",
            key_length: 128,
            permissions: lopdf::Permissions::all(),
        };
        let state = lopdf::EncryptionState::try_from(enc).unwrap();
        d.encrypt(&state).unwrap();
    }
    d.save(p).unwrap();
}
fn request(files: Vec<PathBuf>, action: Action) -> Request {
    Request {
        files,
        directory: None,
        priority: 0,
        suffix: String::new(),
        policy: Policy::Number,
        plan: Plan {
            version: 1,
            id: "single".into(),
            name: "pdf".into(),
            steps: vec![Step {
                enabled: true,
                action,
            }],
            failure: Failure::Continue,
        },
    }
}
#[test]
fn pdf_roundtrip() {
    let d = tempfile::tempdir().unwrap();
    let a = d.path().join("文档 甲.pdf");
    let b = d.path().join("文档 乙.pdf");
    make(&a, 3, false, false);
    make(&b, 1, false, false);
    let original = fs::read(&a).unwrap();
    let mut flow = request(vec![a.clone(), b.clone()], PdfMerge(Default::default()));
    flow.plan = dropkit_engine::workflow::examples().pop().unwrap();
    let output = execute(&flow, &mut Control::default()).unwrap();
    assert!(output.output_files[0].ends_with("文档 甲-merged.pdf"));
    assert_eq!(
        Document::load(&output.output_files[0])
            .unwrap()
            .get_pages()
            .len(),
        4
    );
    let run = |files, action| execute(&request(files, action), &mut Control::default()).unwrap();
    let merged = run(vec![a.clone(), b], PdfMerge(Options::default()));
    let doc = Document::load(&merged.output_files[0]).unwrap();
    assert_eq!(doc.get_pages().len(), 4);
    assert!(doc.extract_text(&[2]).unwrap().contains("Page 2"));
    let split = run(vec![a.clone()], PdfSplit(Options::default()));
    assert_eq!(split.output_files.len(), 3);
    for (i, p) in split.output_files.iter().enumerate() {
        let doc = Document::load(p).unwrap();
        assert_eq!(doc.get_pages().len(), 1);
        assert!(
            doc.extract_text(&[1])
                .unwrap()
                .contains(&format!("Page {}", i + 1))
        );
    }
    let extract = run(
        vec![a.clone()],
        PdfExtract(Options {
            pages: "3,1".into(),
            ..Default::default()
        }),
    );
    assert_eq!(
        Document::load(&extract.output_files[0])
            .unwrap()
            .get_pages()
            .len(),
        2
    );
    let order = run(
        vec![a.clone()],
        PdfReorder(Options {
            pages: "3-1".into(),
            ..Default::default()
        }),
    );
    assert!(
        Document::load(&order.output_files[0])
            .unwrap()
            .extract_text(&[1])
            .unwrap()
            .contains("Page 3")
    );
    let rotate = run(
        vec![a.clone()],
        PdfRotate(Options {
            pages: "2".into(),
            ..Default::default()
        }),
    );
    let doc = Document::load(&rotate.output_files[0]).unwrap();
    assert_eq!(
        doc.get_dictionary(doc.get_pages()[&2])
            .unwrap()
            .get(b"Rotate")
            .unwrap()
            .as_i64()
            .unwrap(),
        90
    );
    assert_eq!(fs::read(a).unwrap(), original);
}
#[test]
fn signatures_password_and_invalid_pdf() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path().join("secure.pdf");
    make(&p, 1, true, false);
    let r = request(vec![p.clone()], PdfRotate(Options::default()));
    assert!(pdf::inspect(&p).unwrap()["signed"].as_bool().unwrap());
    assert_eq!(
        execute(&r, &mut Control::default()).unwrap_err().code,
        Code::Signed
    );
    make(&p, 1, false, true);
    assert_eq!(pdf::inspect(&p).unwrap()["encrypted"], true);
    assert_eq!(
        execute(&r, &mut Control::default()).unwrap_err().code,
        Code::Encrypted
    );
    let mut ctrl = Control::default();
    std::sync::Arc::make_mut(&mut ctrl.secrets).insert(p.clone(), "test-access".to_string().into());
    let rq = request(
        vec![p.clone()],
        PdfRotate(Options {
            plain_output: true,
            ..Default::default()
        }),
    );
    let result = execute(&rq, &mut ctrl).unwrap();
    assert!(
        !Document::load(&result.output_files[0])
            .unwrap()
            .is_encrypted()
    );
    assert!(!serde_json::to_string(&rq).unwrap().contains("test-access"));
    fs::write(&p, b"%PDF-1.7 damaged").unwrap();
    assert!(pdf::inspect(&p).is_err());
    assert!(pdf::selection("0-3", 5).is_err());
    assert!(pdf::selection("1,1", 5).is_err());
}
