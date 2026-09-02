#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

#[cfg(not(target_os = "windows"))]
fn main() {
    eprintln!("pdf2pdfa-gui is only available on Windows");
}

#[cfg(target_os = "windows")]
fn main() {
    std::process::exit(windows_app::run());
}

#[cfg(target_os = "windows")]
mod windows_app {
    use std::{
        cell::RefCell,
        ffi::{OsStr, OsString},
        iter,
        mem::size_of,
        os::windows::ffi::{OsStrExt, OsStringExt},
        path::PathBuf,
        ptr::{null, null_mut},
        thread,
    };

    use pdf2pdfa::{
        AppError, ConversionReport,
        cli::{Cli, PdfaPart},
        default_output_path,
    };
    use windows_sys::Win32::{
        Foundation::{HWND, LPARAM, LRESULT, WPARAM},
        Graphics::Gdi::{COLOR_WINDOW, DEFAULT_GUI_FONT, GetStockObject, HBRUSH, UpdateWindow},
        System::LibraryLoader::GetModuleHandleW,
        UI::{
            Controls::Dialogs::{
                GetOpenFileNameW, OFN_EXPLORER, OFN_FILEMUSTEXIST, OFN_NOCHANGEDIR,
                OFN_PATHMUSTEXIST, OPENFILENAMEW,
            },
            Input::KeyboardAndMouse::EnableWindow,
            Shell::{DragAcceptFiles, DragFinish, DragQueryFileW, HDROP, ShellExecuteW},
            WindowsAndMessaging::{
                BN_CLICKED, BS_DEFPUSHBUTTON, BS_PUSHBUTTON, CB_ADDSTRING, CB_GETCURSEL,
                CB_SETCURSEL, CBS_DROPDOWNLIST, CS_HREDRAW, CS_VREDRAW, CW_USEDEFAULT,
                CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, ES_AUTOHSCROLL,
                ES_READONLY, GetMessageW, HMENU, IDC_ARROW, IDI_APPLICATION, IDYES, LoadCursorW,
                LoadIconW, MB_ICONERROR, MB_ICONINFORMATION, MB_ICONQUESTION, MB_ICONWARNING,
                MB_OK, MB_YESNO, MSG, MessageBoxW, PostMessageW, PostQuitMessage, RegisterClassW,
                SW_HIDE, SW_SHOW, SW_SHOWNORMAL, SendMessageW, SetWindowTextW, ShowWindow,
                TranslateMessage, WM_APP, WM_CLOSE, WM_COMMAND, WM_CREATE, WM_DESTROY,
                WM_DROPFILES, WM_SETFONT, WNDCLASSW, WS_BORDER, WS_CAPTION, WS_CHILD,
                WS_EX_ACCEPTFILES, WS_EX_APPWINDOW, WS_EX_CLIENTEDGE, WS_MINIMIZEBOX,
                WS_OVERLAPPED, WS_SYSMENU, WS_TABSTOP, WS_VISIBLE, WS_VSCROLL,
            },
        },
    };

    const APP_TITLE: &str = "PDF2PDFA";
    const CLASS_NAME: &str = "PDF2PDFA_NATIVE_WINDOW";
    const WM_CONVERSION_FINISHED: u32 = WM_APP + 1;

    const ID_INPUT: usize = 101;
    const ID_BROWSE: usize = 102;
    const ID_PROFILE: usize = 103;
    const ID_CONVERT: usize = 104;
    const ID_STATUS: usize = 105;
    const ID_OPEN_FOLDER: usize = 106;

    thread_local! {
        static STATE: RefCell<Option<AppState>> = const { RefCell::new(None) };
    }

    struct AppState {
        window: HWND,
        input_control: HWND,
        browse_button: HWND,
        profile_control: HWND,
        convert_button: HWND,
        status_control: HWND,
        open_folder_button: HWND,
        input: Option<PathBuf>,
        output: Option<PathBuf>,
        converting: bool,
    }

    struct ConversionFinished(Result<ConversionReport, AppError>);

    pub fn run() -> i32 {
        let arguments: Vec<OsString> = std::env::args_os().skip(1).collect();
        if arguments
            .first()
            .is_some_and(|argument| argument == "--smoke-test")
        {
            return run_smoke_test(&arguments);
        }

        let initial_input = arguments.first().map(PathBuf::from);
        run_window(initial_input)
    }

    fn run_smoke_test(arguments: &[OsString]) -> i32 {
        if arguments.len() != 3 {
            return 64;
        }

        let cli = Cli {
            input: PathBuf::from(&arguments[1]),
            output: Some(PathBuf::from(&arguments[2])),
            part: PdfaPart::Two,
            overwrite: false,
            ghostscript: None,
            validate: false,
            verapdf: None,
            verbose: 0,
        };

        match pdf2pdfa::run(cli) {
            Ok(_) => 0,
            Err(error) => i32::from(error.exit_code()),
        }
    }

    fn run_window(initial_input: Option<PathBuf>) -> i32 {
        let class_name = wide_text(CLASS_NAME);
        let title = wide_text(APP_TITLE);

        let (instance, window) = unsafe {
            let instance = GetModuleHandleW(null());
            let class = WNDCLASSW {
                style: CS_HREDRAW | CS_VREDRAW,
                lpfnWndProc: Some(window_proc),
                hInstance: instance,
                hIcon: LoadIconW(null_mut(), IDI_APPLICATION),
                hCursor: LoadCursorW(null_mut(), IDC_ARROW),
                hbrBackground: (COLOR_WINDOW + 1) as usize as HBRUSH,
                lpszClassName: class_name.as_ptr(),
                ..WNDCLASSW::default()
            };

            if RegisterClassW(&class) == 0 {
                show_message(
                    null_mut(),
                    "No se pudo iniciar la interfaz de Windows.",
                    MB_OK | MB_ICONERROR,
                );
                return 1;
            }

            let window = CreateWindowExW(
                WS_EX_APPWINDOW | WS_EX_ACCEPTFILES,
                class_name.as_ptr(),
                title.as_ptr(),
                WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX,
                CW_USEDEFAULT,
                CW_USEDEFAULT,
                670,
                330,
                null_mut(),
                null_mut(),
                instance,
                null(),
            );
            (instance, window)
        };

        if instance.is_null() || window.is_null() {
            unsafe {
                show_message(
                    null_mut(),
                    "No se pudo crear la ventana principal.",
                    MB_OK | MB_ICONERROR,
                );
            }
            return 1;
        }

        unsafe {
            DragAcceptFiles(window, 1);
            ShowWindow(window, SW_SHOW);
            UpdateWindow(window);
        }

        if let Some(path) = initial_input {
            select_input(path);
        }

        let mut message = MSG::default();
        loop {
            let result = unsafe { GetMessageW(&mut message, null_mut(), 0, 0) };
            if result == -1 {
                return 1;
            }
            if result == 0 {
                return message.wParam as i32;
            }
            unsafe {
                TranslateMessage(&message);
                DispatchMessageW(&message);
            }
        }
    }

    unsafe extern "system" fn window_proc(
        window: HWND,
        message: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        match message {
            WM_CREATE => match create_controls(window) {
                Some(state) => {
                    STATE.with(|current| current.replace(Some(state)));
                    0
                }
                None => -1,
            },
            WM_COMMAND => {
                handle_command(wparam);
                0
            }
            WM_DROPFILES => {
                handle_drop(wparam as HDROP);
                0
            }
            WM_CONVERSION_FINISHED => {
                finish_conversion(lparam);
                0
            }
            WM_CLOSE => {
                let converting = STATE.with(|state| {
                    state
                        .borrow()
                        .as_ref()
                        .is_some_and(|state| state.converting)
                });
                if converting {
                    unsafe {
                        show_message(
                            window,
                            "Espera a que termine la conversión antes de cerrar la aplicación.",
                            MB_OK | MB_ICONWARNING,
                        );
                    }
                } else {
                    unsafe {
                        DestroyWindow(window);
                    }
                }
                0
            }
            WM_DESTROY => {
                STATE.with(|state| state.replace(None));
                unsafe {
                    PostQuitMessage(0);
                }
                0
            }
            _ => unsafe { DefWindowProcW(window, message, wparam, lparam) },
        }
    }

    fn create_controls(window: HWND) -> Option<AppState> {
        let heading = create_control(
            window,
            "STATIC",
            "Convertir un PDF a PDF/A",
            24,
            20,
            610,
            24,
            WS_CHILD | WS_VISIBLE,
            0,
            0,
        )?;
        let instructions = create_control(
            window,
            "STATIC",
            "Selecciona un archivo PDF o arrástralo sobre esta ventana.",
            24,
            50,
            610,
            22,
            WS_CHILD | WS_VISIBLE,
            0,
            0,
        )?;
        let input_control = create_control(
            window,
            "EDIT",
            "",
            24,
            82,
            485,
            27,
            WS_CHILD
                | WS_VISIBLE
                | WS_BORDER
                | WS_TABSTOP
                | ES_AUTOHSCROLL as u32
                | ES_READONLY as u32,
            WS_EX_CLIENTEDGE,
            ID_INPUT,
        )?;
        let browse_button = create_control(
            window,
            "BUTTON",
            "Seleccionar…",
            520,
            81,
            115,
            29,
            WS_CHILD | WS_VISIBLE | WS_TABSTOP | BS_PUSHBUTTON as u32,
            0,
            ID_BROWSE,
        )?;
        let profile_label = create_control(
            window,
            "STATIC",
            "Formato de salida:",
            24,
            129,
            115,
            22,
            WS_CHILD | WS_VISIBLE,
            0,
            0,
        )?;
        let profile_control = create_control(
            window,
            "COMBOBOX",
            "",
            145,
            124,
            250,
            130,
            WS_CHILD | WS_VISIBLE | WS_TABSTOP | WS_VSCROLL | CBS_DROPDOWNLIST as u32,
            0,
            ID_PROFILE,
        )?;
        let convert_button = create_control(
            window,
            "BUTTON",
            "Convertir",
            520,
            121,
            115,
            34,
            WS_CHILD | WS_VISIBLE | WS_TABSTOP | BS_DEFPUSHBUTTON as u32,
            0,
            ID_CONVERT,
        )?;
        let status_control = create_control(
            window,
            "STATIC",
            "Selecciona un archivo para comenzar.",
            24,
            174,
            610,
            42,
            WS_CHILD | WS_VISIBLE,
            0,
            ID_STATUS,
        )?;
        let open_folder_button = create_control(
            window,
            "BUTTON",
            "Abrir carpeta",
            24,
            225,
            140,
            30,
            WS_CHILD | WS_TABSTOP | BS_PUSHBUTTON as u32,
            0,
            ID_OPEN_FOLDER,
        )?;

        let controls = [
            heading,
            instructions,
            input_control,
            browse_button,
            profile_label,
            profile_control,
            convert_button,
            status_control,
            open_folder_button,
        ];
        let font = unsafe { GetStockObject(DEFAULT_GUI_FONT) };
        for control in controls {
            unsafe {
                SendMessageW(control, WM_SETFONT, font as usize, 1);
            }
        }

        for label in [
            "PDF/A-1b — máxima compatibilidad",
            "PDF/A-2b — recomendado",
            "PDF/A-3b — permite adjuntos",
        ] {
            let label = wide_text(label);
            unsafe {
                SendMessageW(profile_control, CB_ADDSTRING, 0, label.as_ptr() as LPARAM);
            }
        }
        unsafe {
            SendMessageW(profile_control, CB_SETCURSEL, 1, 0);
            EnableWindow(convert_button, 0);
            ShowWindow(open_folder_button, SW_HIDE);
        }

        Some(AppState {
            window,
            input_control,
            browse_button,
            profile_control,
            convert_button,
            status_control,
            open_folder_button,
            input: None,
            output: None,
            converting: false,
        })
    }

    #[allow(clippy::too_many_arguments)]
    fn create_control(
        parent: HWND,
        class: &str,
        text: &str,
        x: i32,
        y: i32,
        width: i32,
        height: i32,
        style: u32,
        extended_style: u32,
        identifier: usize,
    ) -> Option<HWND> {
        let class = wide_text(class);
        let text = wide_text(text);
        let control = unsafe {
            CreateWindowExW(
                extended_style,
                class.as_ptr(),
                text.as_ptr(),
                style,
                x,
                y,
                width,
                height,
                parent,
                identifier as HMENU,
                GetModuleHandleW(null()),
                null(),
            )
        };
        (!control.is_null()).then_some(control)
    }

    fn handle_command(wparam: WPARAM) {
        let identifier = wparam & 0xffff;
        let notification = (wparam >> 16) as u32;
        if notification != BN_CLICKED {
            return;
        }

        match identifier {
            ID_BROWSE => {
                let window = STATE.with(|state| {
                    state
                        .borrow()
                        .as_ref()
                        .map_or(null_mut(), |state| state.window)
                });
                if let Some(path) = browse_for_pdf(window) {
                    select_input(path);
                }
            }
            ID_CONVERT => start_conversion(),
            ID_OPEN_FOLDER => open_output_folder(),
            _ => {}
        }
    }

    fn browse_for_pdf(owner: HWND) -> Option<PathBuf> {
        let mut file = vec![0_u16; 32_768];
        let filter: Vec<u16> = "Archivos PDF (*.pdf)\0*.pdf\0Todos los archivos (*.*)\0*.*\0\0"
            .encode_utf16()
            .collect();
        let title = wide_text("Selecciona el PDF que quieres convertir");
        let extension = wide_text("pdf");
        let mut dialog = OPENFILENAMEW {
            lStructSize: size_of::<OPENFILENAMEW>() as u32,
            hwndOwner: owner,
            lpstrFilter: filter.as_ptr(),
            lpstrFile: file.as_mut_ptr(),
            nMaxFile: file.len() as u32,
            lpstrTitle: title.as_ptr(),
            Flags: OFN_EXPLORER | OFN_FILEMUSTEXIST | OFN_PATHMUSTEXIST | OFN_NOCHANGEDIR,
            lpstrDefExt: extension.as_ptr(),
            ..OPENFILENAMEW::default()
        };

        if unsafe { GetOpenFileNameW(&mut dialog) } == 0 {
            return None;
        }

        let length = file.iter().position(|character| *character == 0)?;
        Some(PathBuf::from(OsString::from_wide(&file[..length])))
    }

    fn handle_drop(drop: HDROP) {
        let length = unsafe { DragQueryFileW(drop, 0, null_mut(), 0) };
        if length > 0 {
            let mut path = vec![0_u16; length as usize + 1];
            let copied = unsafe { DragQueryFileW(drop, 0, path.as_mut_ptr(), path.len() as u32) };
            if copied > 0 {
                select_input(PathBuf::from(OsString::from_wide(&path[..copied as usize])));
            }
        }
        unsafe {
            DragFinish(drop);
        }
    }

    fn select_input(path: PathBuf) {
        let (input_control, convert_button, status_control, open_folder_button) = STATE
            .with(|state| {
                let mut state = state.borrow_mut();
                let state = state.as_mut()?;
                if state.converting {
                    return None;
                }
                state.input = Some(path.clone());
                state.output = None;
                Some((
                    state.input_control,
                    state.convert_button,
                    state.status_control,
                    state.open_folder_button,
                ))
            })
            .unwrap_or((null_mut(), null_mut(), null_mut(), null_mut()));

        if input_control.is_null() {
            return;
        }

        set_text(input_control, path.as_os_str());
        set_text(
            status_control,
            OsStr::new(&format!("Salida: {}", default_output_path(&path).display())),
        );
        unsafe {
            EnableWindow(convert_button, 1);
            ShowWindow(open_folder_button, SW_HIDE);
        }
    }

    fn start_conversion() {
        let selection = STATE.with(|state| {
            let state = state.borrow();
            let state = state.as_ref()?;
            let input = state.input.clone()?;
            let selected = unsafe { SendMessageW(state.profile_control, CB_GETCURSEL, 0, 0) };
            let part = match selected {
                0 => PdfaPart::One,
                2 => PdfaPart::Three,
                _ => PdfaPart::Two,
            };
            Some((state.window, input, part))
        });
        let Some((window, input, part)) = selection else {
            return;
        };

        let output = default_output_path(&input);
        let overwrite = if output.exists() {
            let answer = unsafe {
                show_message(
                    window,
                    &format!(
                        "El archivo de salida ya existe:\r\n\r\n{}\r\n\r\n¿Quieres reemplazarlo?",
                        output.display()
                    ),
                    MB_YESNO | MB_ICONQUESTION,
                )
            };
            if answer != IDYES {
                return;
            }
            true
        } else {
            false
        };

        let handles = STATE.with(|state| {
            let mut state = state.borrow_mut();
            let state = state.as_mut()?;
            state.converting = true;
            state.output = None;
            Some((
                state.browse_button,
                state.profile_control,
                state.convert_button,
                state.status_control,
                state.open_folder_button,
            ))
        });
        let Some((browse, profile, convert, status, open_folder)) = handles else {
            return;
        };

        set_text(status, OsStr::new("Convirtiendo… Por favor, espera."));
        unsafe {
            EnableWindow(browse, 0);
            EnableWindow(profile, 0);
            EnableWindow(convert, 0);
            ShowWindow(open_folder, SW_HIDE);
            UpdateWindow(window);
        }

        let window_value = window as usize;
        thread::spawn(move || {
            let result = pdf2pdfa::run(Cli {
                input,
                output: None,
                part,
                overwrite,
                ghostscript: None,
                validate: false,
                verapdf: None,
                verbose: 0,
            });
            let finished = Box::new(ConversionFinished(result));
            let pointer = Box::into_raw(finished);
            let posted = unsafe {
                PostMessageW(
                    window_value as HWND,
                    WM_CONVERSION_FINISHED,
                    0,
                    pointer as LPARAM,
                )
            };
            if posted == 0 {
                unsafe {
                    drop(Box::from_raw(pointer));
                }
            }
        });
    }

    fn finish_conversion(lparam: LPARAM) {
        if lparam == 0 {
            return;
        }
        let finished = unsafe { Box::from_raw(lparam as *mut ConversionFinished) };
        let ConversionFinished(result) = *finished;

        let handles = STATE.with(|state| {
            let mut state = state.borrow_mut();
            let state = state.as_mut()?;
            state.converting = false;
            if let Ok(report) = &result {
                state.output = Some(report.output.clone());
            }
            Some((
                state.window,
                state.browse_button,
                state.profile_control,
                state.convert_button,
                state.status_control,
                state.open_folder_button,
            ))
        });
        let Some((window, browse, profile, convert, status, open_folder)) = handles else {
            return;
        };

        unsafe {
            EnableWindow(browse, 1);
            EnableWindow(profile, 1);
            EnableWindow(convert, 1);
        }

        match result {
            Ok(report) => {
                set_text(
                    status,
                    OsStr::new(&format!("Completado: {}", report.output.display())),
                );
                unsafe {
                    ShowWindow(open_folder, SW_SHOW);
                    show_message(
                        window,
                        &format!(
                            "El archivo PDF/A-{}b se ha creado correctamente:\r\n\r\n{}",
                            report.part,
                            report.output.display()
                        ),
                        MB_OK | MB_ICONINFORMATION,
                    );
                }
            }
            Err(error) => {
                set_text(status, OsStr::new("No se pudo completar la conversión."));
                unsafe {
                    show_message(
                        window,
                        &format!("No se pudo convertir el documento.\r\n\r\n{error}"),
                        MB_OK | MB_ICONERROR,
                    );
                }
            }
        }
    }

    fn open_output_folder() {
        let selection = STATE.with(|state| {
            let state = state.borrow();
            let state = state.as_ref()?;
            let folder = state.output.as_ref()?.parent()?.to_path_buf();
            Some((state.window, folder))
        });
        let Some((window, folder)) = selection else {
            return;
        };

        let operation = wide_text("open");
        let folder = wide_os(folder.as_os_str());
        unsafe {
            ShellExecuteW(
                window,
                operation.as_ptr(),
                folder.as_ptr(),
                null(),
                null(),
                SW_SHOWNORMAL,
            );
        }
    }

    fn set_text(window: HWND, text: &OsStr) {
        let text = wide_os(text);
        unsafe {
            SetWindowTextW(window, text.as_ptr());
        }
    }

    unsafe fn show_message(window: HWND, message: &str, style: u32) -> i32 {
        let message = wide_text(message);
        let title = wide_text(APP_TITLE);
        unsafe { MessageBoxW(window, message.as_ptr(), title.as_ptr(), style) }
    }

    fn wide_text(value: &str) -> Vec<u16> {
        wide_os(OsStr::new(value))
    }

    fn wide_os(value: &OsStr) -> Vec<u16> {
        value.encode_wide().chain(iter::once(0)).collect()
    }
}
