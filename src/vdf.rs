//! Lector/escritor mínimo de VDF de texto (el formato de Valve: loginusers.vdf, registry.vdf).
#[derive(Clone, Debug, PartialEq)]
pub enum Nodo {
    Texto(String),
    Obj(Vec<(String, Nodo)>),
}

impl Nodo {
    pub fn obj(&self) -> Option<&Vec<(String, Nodo)>> {
        if let Nodo::Obj(v) = self { Some(v) } else { None }
    }
    pub fn obj_mut(&mut self) -> Option<&mut Vec<(String, Nodo)>> {
        if let Nodo::Obj(v) = self { Some(v) } else { None }
    }
    /// Hijo por clave (sin distinguir mayúsculas, como hace Steam).
    pub fn hijo(&self, k: &str) -> Option<&Nodo> {
        self.obj()?.iter().find(|(c, _)| c.eq_ignore_ascii_case(k)).map(|(_, n)| n)
    }
    pub fn hijo_mut(&mut self, k: &str) -> Option<&mut Nodo> {
        self.obj_mut()?.iter_mut().find(|(c, _)| c.eq_ignore_ascii_case(k)).map(|(_, n)| n)
    }
    pub fn texto(&self, k: &str) -> Option<&str> {
        match self.hijo(k)? { Nodo::Texto(t) => Some(t), _ => None }
    }
    /// Pone (o crea) un valor de texto.
    pub fn poner(&mut self, k: &str, v: &str) {
        if let Some(n) = self.hijo_mut(k) { *n = Nodo::Texto(v.into()); return; }
        if let Some(o) = self.obj_mut() { o.push((k.into(), Nodo::Texto(v.into()))); }
    }
    /// Recorre una ruta de objetos creando los que falten.
    #[cfg(not(target_os = "windows"))]
    pub fn ruta_mut(&mut self, ruta: &[&str]) -> Option<&mut Nodo> {
        let mut n = self;
        for k in ruta {
            if n.hijo(k).is_none() { n.obj_mut()?.push((k.to_string(), Nodo::Obj(Vec::new()))); }
            n = n.hijo_mut(k)?;
        }
        Some(n)
    }
    #[cfg(any(not(target_os = "windows"), test))]
    pub fn ruta(&self, ruta: &[&str]) -> Option<&Nodo> {
        let mut n = self;
        for k in ruta { n = n.hijo(k)?; }
        Some(n)
    }
}

fn fichas(t: &str) -> Vec<String> {
    let mut v = Vec::new();
    let mut it = t.chars().peekable();
    while let Some(c) = it.next() {
        match c {
            '"' => {
                let mut s = String::new();
                while let Some(c) = it.next() {
                    match c {
                        '\\' => { if let Some(n) = it.next() { s.push(match n { 'n' => '\n', 't' => '\t', o => o }); } }
                        '"' => break,
                        o => s.push(o),
                    }
                }
                v.push(format!("\"{s}"));
            }
            '{' | '}' => v.push(c.to_string()),
            '/' if it.peek() == Some(&'/') => { for c in it.by_ref() { if c == '\n' { break; } } }
            _ => {}
        }
    }
    v
}

/// Lee un VDF completo como objeto raíz.
pub fn leer(t: &str) -> Nodo {
    let f = fichas(t);
    let mut i = 0;
    Nodo::Obj(bloque(&f, &mut i))
}

fn bloque(f: &[String], i: &mut usize) -> Vec<(String, Nodo)> {
    let mut v = Vec::new();
    while *i < f.len() {
        let k = &f[*i];
        if k == "}" { *i += 1; break; }
        let Some(clave) = k.strip_prefix('"') else { *i += 1; continue };
        *i += 1;
        match f.get(*i).map(String::as_str) {
            Some("{") => { *i += 1; v.push((clave.to_string(), Nodo::Obj(bloque(f, i)))); }
            Some(s) if s.starts_with('"') => { v.push((clave.to_string(), Nodo::Texto(s[1..].to_string()))); *i += 1; }
            _ => {}
        }
    }
    v
}

fn esc(s: &str) -> String {
    s.replace('\\', "\\\\").replace('"', "\\\"")
}

pub fn escribir(raiz: &Nodo) -> String {
    let mut out = String::new();
    if let Some(o) = raiz.obj() { for (k, n) in o { nodo(&mut out, k, n, 0); } }
    out
}

fn nodo(out: &mut String, k: &str, n: &Nodo, prof: usize) {
    let tab = "\t".repeat(prof);
    match n {
        Nodo::Texto(t) => out.push_str(&format!("{tab}\"{}\"\t\t\"{}\"\n", esc(k), esc(t))),
        Nodo::Obj(o) => {
            out.push_str(&format!("{tab}\"{}\"\n{tab}{{\n", esc(k)));
            for (k2, n2) in o { nodo(out, k2, n2, prof + 1); }
            out.push_str(&format!("{tab}}}\n"));
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    #[test]
    fn ida_y_vuelta() {
        let t = "\"users\"\n{\n\t\"7656\"\n\t{\n\t\t\"AccountName\"\t\t\"pepe\"\n\t\t\"PersonaName\"\t\t\"Pe \\\"pe\\\"\"\n\t}\n}\n";
        let r = leer(t);
        assert_eq!(r.ruta(&["users", "7656"]).unwrap().texto("accountname"), Some("pepe"));
        assert_eq!(r.ruta(&["users", "7656"]).unwrap().texto("PersonaName"), Some("Pe \"pe\""));
        assert_eq!(leer(&escribir(&r)), r);
    }
}
