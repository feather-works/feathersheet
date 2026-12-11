' ByRef muda a variável de quem chama; ByVal não. O padrão do VBA é ByRef.
'@espera A1 = 20
'@espera A2 = 5
'@espera A3 = 11
'@espera A4 = olá mundo
Sub Dobra(ByRef x As Long)
    x = x * 2
End Sub

Sub NaoMuda(ByVal y As Long)
    y = 999
End Sub

Sub Soma1(z As Long)
    z = z + 1
End Sub

Sub Acrescenta(ByRef s As String, ByVal sufixo As String)
    s = s & sufixo
End Sub

Sub Teste()
    Dim a As Long, b As Long, c As Long, t As String
    a = 10: b = 5: c = 10
    Dobra a
    NaoMuda b
    Call Soma1(c)
    t = "olá"
    Acrescenta t, " mundo"
    Range("A1").Value = a
    Range("A2").Value = b
    Range("A3").Value = c
    Range("A4").Value = t
End Sub
