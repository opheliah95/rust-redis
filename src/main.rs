#![allow(unused_imports)]
use codecrafters_redis::{Data, List, ListTable};
use regex::Regex;
use regex::RegexSet;
use std::borrow::Cow;
use std::collections::HashMap;
use std::io::{self, Read, Write};
use std::io::{BufRead, BufReader, BufWriter};
use std::net::{TcpListener, TcpStream};
use std::rc::Rc;
use std::sync::{Arc, Mutex, RwLock};
use std::thread;
type KeyVal = Arc<Mutex<HashMap<String, Data>>>;
type MyList = Arc<Mutex<List>>;
type MyListTable = Arc<Mutex<HashMap<String, List>>>;

#[tokio::main]
async fn main() {
    // You can use print statements as follows for debugging, they'll be visible when running tests.
    println!("Logs from your program will appear here!");

    // a heapmap to store data
    let mut key_val: KeyVal = Arc::new(Mutex::new(HashMap::new()));
    let mut my_list: MyList = Arc::new(Mutex::new(List::new()));
    let mut my_list_table: MyListTable = Arc::new(Mutex::new(HashMap::new()));
    //tcp listener
    let listener = TcpListener::bind("127.0.0.1:6379").unwrap();

    loop {
        for stream in listener.incoming() {
            match stream {
                Ok(_stream) => {
                    println!("accepted new connection");
                    let value = key_val.clone();
                    let my_list_table_clone: MyListTable = my_list_table.clone();
                    thread::spawn(move || {
                        handle_client(_stream, &value, &my_list_table_clone);
                    });
                }
                Err(e) => {
                    println!("error: {}", e);
                }
            }
        }
    }
}

fn print_stream_content(mut stream: TcpStream, key_val: &KeyVal, list_table: &MyListTable) {
    let mut buffer = [0; 512];
    loop {
        let bytes_read = stream.read(&mut buffer).unwrap();

        if bytes_read == 0 {
            return;
        }

        let incoming = String::from_utf8_lossy(&buffer[..bytes_read]);

        resp_handler(incoming, &mut stream, &key_val, &list_table);
    }
}

fn handle_client(stream: TcpStream, key_val: &KeyVal, list_table: &MyListTable) {
    print_stream_content(stream, &key_val, &list_table);
}

fn write_output_to_stream(mut stream: &TcpStream, output: &str) {
    stream.write_all(output.as_bytes()).unwrap();
    stream.flush().unwrap();
    return;
}

fn format_bulk_string(input: &str) -> String {
    let arg_len = input.len();
    if arg_len == 0 {
        return "$-1\r\n".to_string();
    }
    let output = format!("${arg_len}\r\n{input}\r\n");
    return output;
}

fn format_interger(input: usize) -> String {
    return format!(":{input}\r\n");
}

fn resp_handler(cow: Cow<'_, str>, stream: &TcpStream, key_val: &KeyVal, list_table: &MyListTable) {
    let null_string = "$-1\r\n";
    let re_array_start = Regex::new(r"\*(?<len>\d)\r\n").unwrap(); // find the len
    let re_array_content = Regex::new(r"\$(?<len>\d+)\r\n(?<txt>(.*))\r\n").unwrap();
    let Some(arr_len) = re_array_start.captures(&cow) else {
        eprintln!("{} not an array", &cow);
        return;
    };

    //eprintln!("the array len is {}", &arr_len["len"]);
    let captures: Vec<&str> = re_array_content
        .captures_iter(&cow)
        .map(|c| c.name("txt").unwrap().as_str())
        .collect();

    eprintln!("captured array: {:?}", captures);
    match captures.as_slice() {
        ["ECHO", content] => {
            //let args = &captures[1..];
            if captures.len() == 2 {
                let output = format_bulk_string(content);
                write_output_to_stream(stream, &output);
            }
        }
        ["SET", ..] => {
            let key = captures[1].to_string();
            let val = captures[2].to_string();
            let mut px: u64 = 0;
            let mut ex: u64 = 0;

            if captures.len() > 3 {
                if captures.contains(&"PX") {
                    px = captures[4].parse().unwrap();
                } else if captures.contains(&"EX") {
                    ex = captures[4].parse().unwrap();
                }

                eprintln!("ex is {ex} in sec and px is {px} in mil")
            }
            {
                let mut map = key_val.lock().unwrap();
                // eprintln!("SET {key} = {val}");
                // init new field and start timer
                let mut data = Data::new(val, ex, px);
                data.init_timer();
                map.insert(key, data);
                write_output_to_stream(stream, "+OK\r\n");
            }
        }
        ["GET", ..] => {
            let key = captures[1];
            {
                {
                    let mut map = key_val.lock().unwrap();
                    eprintln!("all keys in map {:?} vs the key ={key}", map.keys());
                    match map.get_mut(key) {
                        Some(data) => {
                            data.check_timer(); // see if key expired
                            if &data.value == null_string {
                                write_output_to_stream(stream, null_string);
                                return;
                            }
                            let output = format_bulk_string(&data.value);
                            write_output_to_stream(stream, &output);
                        }
                        None => {
                            write_output_to_stream(stream, null_string);
                        }
                    }
                }
            }
        }
        ["RPUSH", name, ..] => {
            let contents = captures[2..].to_owned();
            let name_owned = name.to_owned();
            eprintln!("RPUSH reached: ...name is {name}, contents={:?}", contents);
            // check if list exist
            {
                let mut list_unlocked = list_table.lock().unwrap();
                //eprintln!("unlocked hashmap keys = {:?}", list_unlocked.keys());
                match list_unlocked.get_mut(name_owned) {
                    Some(lst) => {
                        eprintln!(
                            "[RPUSH] list found -> LIST_NAME={name_owned}, current_content={:?}",
                            lst.elements
                        );
                        amend_rpush_list(stream, contents, lst);
                    }
                    None => {
                        eprintln!("[RPUSH] list not found, creating lst={name_owned}");
                        let mut lst = List::new();
                        lst.update_name(name_owned);
                        amend_rpush_list(stream, contents, &mut lst);
                        // add to hashmap
                        list_unlocked.insert(name_owned.to_string(), lst);
                    }
                }
            }
        }

        // left insertation
        ["LPUSH", name, ..] => {
            let contents = captures[2..].to_owned();
            let name_owned = name.to_owned();
            eprintln!("RPUSH reached: ...name is {name}, contents={:?}", contents);
            // check if list exist
            {
                let mut list_unlocked = list_table.lock().unwrap();
                //eprintln!("unlocked hashmap keys = {:?}", list_unlocked.keys());
                match list_unlocked.get_mut(name_owned) {
                    Some(lst) => {
                        eprintln!(
                            "[RPUSH] list found -> LIST_NAME={name_owned}, current_content={:?}",
                            lst.elements
                        );
                        amend_lpush_list(stream, contents, lst);
                    }
                    None => {
                        eprintln!("[RPUSH] list not found, creating lst={name_owned}");
                        let mut lst = List::new();
                        lst.update_name(name_owned);
                        amend_lpush_list(stream, contents, &mut lst);
                        // add to hashmap
                        list_unlocked.insert(name_owned.to_string(), lst);
                    }
                }
            }
        }

        ["LRANGE", name, ..] => {
            let contents = captures[2..].to_owned();

            let name_owned = name.to_owned();

            if contents.len() != 2 {
                // print an empty array
                write_output_to_stream(stream, "*0\r\n");
            }

            // check if list exist
            {
                let mut list_unlocked = list_table.lock().unwrap();
                //eprintln!("unlocked hashmap keys = {:?}", list_unlocked.keys());
                match list_unlocked.get_mut(name_owned) {
                    Some(lst) => {
                        let lst_len = lst.get_list_len();
                        let start = refactor_negative_index(contents[0], lst_len);
                        let end = refactor_negative_index(contents[1], lst_len);

                        let res = lst.get_range(start, end);
                        print_resp_array(stream, res);
                    }
                    None => {
                        // return an empty array
                        write_output_to_stream(stream, "*0\r\n");
                    }
                }
            }
        }

        // get len of keys
        ["LLEN", ..] => {
            let name_owned = &captures[1].to_owned();
            if captures.len() != 2 {
                write_output_to_stream(stream, ":0\r\n");
            }

            // check if list exist
            {
                let mut list_unlocked = list_table.lock().unwrap();
                //eprintln!("unlocked hashmap keys = {:?}", list_unlocked.keys());
                match list_unlocked.get_mut(name_owned) {
                    Some(lst) => {
                        let output = format_interger(lst.get_list_len());
                        write_output_to_stream(stream, &output);
                    }
                    None => {
                        // return an empty array
                        write_output_to_stream(stream, ":0\r\n");
                    }
                }
            }
        }

        // remove the first key
        ["LPOP", ..] => {
            let name_owned = &captures[1].to_owned();

            // check if list exist
            {
                let mut list_unlocked = list_table.lock().unwrap();
                //eprintln!("unlocked hashmap keys = {:?}", list_unlocked.keys());
                match list_unlocked.get_mut(name_owned) {
                    Some(lst) => {
                        // remove single element
                        if captures.len() == 2 {
                            let output = format_bulk_string(&lst.remove_first_val());
                            write_output_to_stream(stream, &output);
                        }
                        // remove multiple element
                        else if captures.len() > 2 {
                            let can_parse = captures[1].parse::<usize>().is_ok();
                            if can_parse {
                                let num_to_remove: usize = captures[1].parse().unwrap();
                                let res = lst.remove_mult_val(num_to_remove);
                                print_resp_array(stream, res);
                            } else {
                                let output = format_bulk_string(&lst.remove_first_val());
                                write_output_to_stream(stream, &output);
                            }
                        } else {
                            write_output_to_stream(stream, "*0\r\n");
                        }
                    }
                    None => {
                        // return an empty array
                        write_output_to_stream(stream, "*0\r\n");
                    }
                }
            }
        }

        ["PING", ..] => {
            write_output_to_stream(stream, "+PONG\r\n");
        }
        _ => {}
    }
}

fn refactor_negative_index(idx: &str, lst_len: usize) -> usize {
    match idx.parse::<usize>() {
        Ok(val) => val,
        Err(e) => {
            eprintln!("cannot convernt start  value to usize: {} ", e);
            let negative = idx.parse::<i16>().unwrap_or(0);
            let res = negative + lst_len as i16;
            eprintln!(
                "refactored usize is: {res}, negatve_idx is {negative}, len={}",
                lst_len
            );
            if res >= 0 { res as usize } else { 0 }
        }
    }
}

fn amend_rpush_list(stream: &TcpStream, contents: Vec<&str>, lst: &mut List) {
    contents.iter().for_each(|a| lst.add_to_back(a.to_string()));
    let output = format_interger(lst.get_list_len());
    write_output_to_stream(stream, &output);
}

// lpush
fn amend_lpush_list(stream: &TcpStream, contents: Vec<&str>, lst: &mut List) {
    contents
        .iter()
        .for_each(|a| lst.add_to_front(a.to_string()));
    let output = format_interger(lst.get_list_len());
    write_output_to_stream(stream, &output);
}

fn print_resp_array(stream: &TcpStream, contents: Vec<String>) {
    let mut output = format!("*{}\r\n", contents.len());
    contents.iter().for_each(|a| {
        let formatted = format_bulk_string(a);
        output.push_str(&formatted)
    });
    write_output_to_stream(stream, &output);
}
