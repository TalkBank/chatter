//! Compiled macro-consumer boundaries, not canonical CHAT coverage.

mod caller_macro {
    use crate::model::WriteChat;

    macro_rules! write {
        ($sink:expr, $($tokens:tt)*) => {
            $sink.write_str("caller macro")
        };
    }

    crate::string_newtype! { struct Plain; }
    crate::interned_newtype! {
        struct Interned,
        interner: crate::model::stem_interner()
    }

    // Test concurrency model-macro-hygiene-tests-isolation: only the interner implementation
    // shares synchronized state. Caller scopes own every wrapper and collection value.

    // Test state model-macro-hygiene-tests-state: the interned wrapper uses the synchronized stem
    // interner. Tests assert lexical output and never require global allocation counts.

    /// Guards: A consumer write macro cannot hijack generated wrapper formatting.
    /// Kind: contract
    /// Not a type: Generated wrappers retain their own lexical payload types with fully qualified
    ///   runtime paths. The compiled caller scope deliberately shadows write and observes generated
    ///   Display and CHAT output.
    /// State: [model-macro-hygiene-tests-state]
    /// Concurrency: [model-macro-hygiene-tests-isolation]
    #[test]
    fn caller_macro_cannot_replace_wrapper_display() -> std::fmt::Result {
        use std::fmt::Write;
        let mut control = String::new();
        write!(&mut control, "control")?;
        assert_eq!(control, "caller macro");
        let plain = Plain::new("word");
        let interned = Interned::new("word");
        assert_eq!(plain.as_str(), "word");
        assert_eq!(interned.as_str(), "word");
        assert_eq!(plain.to_string(), "word");
        assert_eq!(interned.to_string(), "word");
        assert_eq!(plain.to_chat_string(), "word");
        assert_eq!(interned.to_chat_string(), "word");
        Ok(())
    }
}

mod caller_types {
    use crate::model::WriteChat;

    crate::string_newtype! { struct String; }
    crate::interned_newtype! {
        struct Result,
        interner: crate::model::stem_interner()
    }
    struct Vec(::std::vec::Vec<u32>);
    crate::collection_newtype_ops!(Vec, u32);

    /// Guards: Consumer String Result and Vec names cannot hijack generated runtime types.
    /// Kind: contract
    /// Not a type: Generated wrappers retain their own lexical payload types with fully qualified
    ///   runtime paths. The compiled shadowing scope exercises JSON conversion collection mutation
    ///   and consuming extraction.
    /// State: [model-macro-hygiene-tests-state]
    /// Concurrency: [model-macro-hygiene-tests-isolation]
    #[test]
    fn wrapper_names_do_not_replace_runtime_types() -> serde_json::Result<()> {
        let text = String::new("word");
        assert_eq!(text.as_str(), "word");
        assert_eq!(String::from(::std::string::String::from("word")), text);
        assert_eq!(text.to_chat_string(), "word");
        assert_eq!(
            serde_json::from_str::<String>(&serde_json::to_string(&text)?)?,
            text
        );

        let interned = Result::new("word");
        assert_eq!(interned.as_str(), "word");
        assert_eq!(Result::from(::std::string::String::from("word")), interned);
        assert_eq!(interned.to_chat_string(), "word");
        assert_eq!(
            serde_json::from_str::<Result>(&serde_json::to_string(&interned)?)?,
            interned
        );

        let mut items = Vec(vec![1, 2, 3]);
        assert_eq!(items.as_slice(), &[1, 2, 3]);
        items.as_mut_slice()[1] = 4;
        items.retain(|item| *item != 1);
        assert_eq!(items.take(), vec![4, 3]);
        assert_eq!(items.into_vec(), [] as [u32; 0]);
        Ok(())
    }
}
