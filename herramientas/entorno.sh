# Para abrir la app en la pantalla del equipo desde una sesión SSH:
#   . herramientas/entorno.sh
_p=$(pgrep -u "$(id -u)" -o lxqt-session)
export DISPLAY=$(tr '\0' '\n' < /proc/$_p/environ | sed -n 's/^DISPLAY=//p')
export XAUTHORITY=$(tr '\0' '\n' < /proc/$_p/environ | sed -n 's/^XAUTHORITY=//p')
export XDG_RUNTIME_DIR=/run/user/$(id -u)
unset _p
