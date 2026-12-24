fn main(){println!("cargo:rerun-if-env-changed=YAESU_ICON_OBJ");if let Ok(obj)=std::env::var("YAESU_ICON_OBJ"){println!("cargo:rustc-link-arg={obj}");}}
