//! 内嵌 TSV 文本库的二分查找。数据按首字段原始字节排序，
//! 查找时直接在字节切片上二分，不需要把整张表加载进内存。

/// 返回首字段（制表符之前）等于 `key` 的整行。
pub fn find_row<'a>(rows: &'a [u8], key: &str) -> Option<&'a [u8]> {
    let mut rows = rows;
    while !rows.is_empty() {
        let mid = rows.len() / 2;
        let start = rows[..mid].iter().rposition(|&b| b == b'\n').map_or(0, |index| index + 1);
        let end = rows[mid..].iter().position(|&b| b == b'\n').map_or(rows.len(), |index| mid + index);
        let row = &rows[start..end];
        let separator = row.iter().position(|&b| b == b'\t')?;
        match row[..separator].cmp(key.as_bytes()) {
            std::cmp::Ordering::Less => rows = rows.get(end + 1..).unwrap_or_default(),
            std::cmp::Ordering::Greater => rows = &rows[..start],
            std::cmp::Ordering::Equal => return Some(row.strip_suffix(b"\r").unwrap_or(row)),
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    const ROWS: &[u8] = "able\t/aɪbəl/\nabsent\t/æbsənt/\nzebra\t/ziːbrə/\n".as_bytes();

    #[test]
    fn finds_rows_by_first_field() {
        assert_eq!(find_row(ROWS, "absent"), Some("absent\t/æbsənt/".as_bytes()));
        assert_eq!(find_row(ROWS, "able"), Some("able\t/aɪbəl/".as_bytes()));
        assert_eq!(find_row(ROWS, "zebra"), Some("zebra\t/ziːbrə/".as_bytes()));
        assert_eq!(find_row(ROWS, "missing"), None);
        assert_eq!(find_row(&[], "able"), None);
    }
}
