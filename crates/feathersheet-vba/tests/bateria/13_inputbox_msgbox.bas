' InputBox pede quantas linhas; MsgBox Sim/Não decide o fim.
'@texto 4
'@espera A1 = 1
'@espera A4 = 16
'@espera A5 = 
'@espera B1 = sim
Sub Teste()
    Dim n As Variant, i As Long, resp As VbMsgBoxResult
    n = InputBox("Quantas linhas?", "Tabela de quadrados", "3")
    If n = "" Then Exit Sub
    For i = 1 To CLng(n)
        Cells(i, 1).Value = i * i
    Next i
    resp = MsgBox("Marcar como pronto?", vbYesNo + vbQuestion, "Fim")
    If resp = vbYes Then Range("B1").Value = "sim" Else Range("B1").Value = "não"
    MsgBox "Pronto: " & n & " linhas", vbInformation
End Sub
