use psefo_edition_spike::{
    R,
    chain::{Chain, OTHER, PSEFIA},
    published, read,
};
use std::path::Path;

fn said<T>(r: R<T>) -> String {
    r.map_or_else(|e| format!("refused: {e}"), |_| "ACCEPTED".into())
}
/// DRAFT PUBLISHED CORRECTED: three directories of the same book.
fn main() -> R<()> {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let [draft, out, corrected] = a.each_dir()?;
    println!("the book as it is      {}", said(published(draft)));
    let mut c = Chain::new()?;
    println!("draft, straight to it  {}", said(c.publish(PSEFIA, &read(draft)?, "")));
    let e = published(out)?;
    println!("from somebody else     {}", said(c.publish(OTHER, &e, "")));
    println!(
        "published edition      {} parts, {} gas (the contract itself: {})",
        e.parts.len(),
        c.publish(PSEFIA, &e, "")?,
        c.deploy_gas
    );
    println!("the same once more     {}", said(c.publish(PSEFIA, &e, "again")));
    let (mut yes, mut most) = (0, 0);
    for (i, p) in e.parts.iter().enumerate() {
        let (ok, gas) = c.contains(&e, p, i)?;
        yes += usize::from(ok);
        most = most.max(gas);
    }
    println!("every part             {yes} of {} are in it, at most {most} gas when paid", e.parts.len());
    let i = e.parts.iter().position(|p| p.starts_with(b"{\"claim\"")).ok_or("no claim")?;
    let part = String::from_utf8(e.parts[i].clone())?;
    println!("a claim                {part}");
    let lie = part.replace("\"verdict\":\"true\"", "\"verdict\":\"false\"");
    assert_ne!(part, lie);
    println!("the claim altered      in it: {}", c.contains(&e, lie.as_bytes(), i)?.0);
    println!("in another place       in it: {}", c.contains(&e, part.as_bytes(), i + 1)?.0);
    let e2 = published(corrected)?;
    println!("corrected, no reason   {}", said(c.publish(PSEFIA, &e2, "")));
    println!("corrected              {} gas", c.publish(PSEFIA, &e2, "one word in chapter 1")?);
    println!("the first one, still   in it: {}", c.contains(&e, part.as_bytes(), i)?.0);
    let f = e2.find("file", "textos/cap01.md").ok_or("no chapter 1")?;
    println!(
        "chapter 1, corrected   in the first: {}, in the second: {}",
        c.contains(&e, &e2.parts[f], f)?.0,
        c.contains(&e2, &e2.parts[f], f)?.0
    );
    Ok(())
}
trait Dirs {
    fn each_dir(&self) -> R<[&Path; 3]>;
}
impl Dirs for Vec<String> {
    fn each_dir(&self) -> R<[&Path; 3]> {
        self.iter().map(Path::new).collect::<Vec<_>>().try_into().map_err(|_| "DRAFT PUBLISHED CORRECTED".into())
    }
}
